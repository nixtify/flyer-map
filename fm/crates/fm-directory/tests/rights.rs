//! Rights of one person: single capabilities on and off, an end, and that neither an invitation nor a change gives more than its maker has.
mod support;
use serde_json::{json, Value};
use support::*;

struct Setup {
    w: World,
    owner: String,
    org: String,
    aktion: String,
}

const HOUR: u64 = 3_600_000;

impl Setup {
    fn new() -> Setup {
        let w = World::new();
        let (owner, org) = w.organisation("anna");
        let aktion = w.aktion(&owner, &org);
        Setup { w, owner, org, aktion }
    }
    fn nord(&self) -> Value {
        json!({ "kind": "gruppe", "org": self.org, "aktion": self.aktion, "gruppe": "nord" })
    }
    fn invite(&self, cookie: &str, role: &str, extra: Value) -> Reply {
        let mut body = json!({ "role": role, "scope": self.nord() });
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        self.w.post("/v6/invites", body, Some(cookie))
    }
    fn redeem(&self, invited: &Reply) -> Reply {
        assert_eq!(invited.status, 201, "{:?}", invited.json);
        self.w.post("/v6/invites/redeem", json!({ "code": invited.json["code"], "display_name": "Berta" }), None)
    }
    fn joined(&self, cookie: &str, role: &str, extra: Value) -> String {
        self.redeem(&self.invite(cookie, role, extra)).cookie.expect("joined")
    }
    /// The one grant of this person.
    fn grant(&self, cookie: &str) -> Value {
        self.w.get("/v6/me", cookie).json["grants"][0].clone()
    }
    fn grant_id(&self, cookie: &str) -> String {
        self.grant(cookie)["id"].as_str().expect("a grant").to_string()
    }
    fn change(&self, cookie: &str, id: &str, body: Value) -> Reply {
        self.w.call("PATCH", &format!("/v6/grants/{id}"), Some(body), Some(cookie))
    }
    fn end(&self, cookie: &str, id: &str) -> Reply {
        self.w.call("DELETE", &format!("/v6/grants/{id}"), None, Some(cookie))
    }
    /// A second owner, with an account of their own.
    fn second_owner(&self) -> (String, String) {
        let (bernd, _) = self.w.organisation("bernd");
        let made = self.w.post("/v6/invites", json!({ "role": "owner", "scope": { "kind": "organisation", "org": self.org } }), Some(&self.owner));
        let joined = self.w.post("/v6/invites/redeem", json!({ "code": made.json["code"] }), Some(&bernd));
        assert_eq!(joined.status, 200, "{:?}", joined.json);
        let grants = joined.json["me"]["grants"].as_array().unwrap().clone();
        let id = grants.iter().find(|g| g["scope"]["org"] == self.org.as_str()).unwrap()["id"].as_str().unwrap().to_string();
        (bernd, id)
    }
}

#[test]
fn an_invitation_carries_single_capabilities_and_nobody_gives_what_they_lack() {
    let s = Setup::new();
    let ben = s.joined(&s.owner, "member", json!({ "plus": ["draw-area", "draw-area"], "minus": ["see-locations"] }));
    let grant = s.grant(&ben);
    assert_eq!((&grant["plus"], &grant["minus"]), (&json!(["draw-area"]), &json!(["see-locations"])));
    assert_eq!(s.invite(&s.owner, "member", json!({ "plus": ["fly"] })).code(), "invalid_request");
    assert_eq!(s.invite(&s.owner, "member", json!({ "minus": "read" })).code(), "invalid_request");

    let lead = s.joined(&s.owner, "lead", json!({ "minus": ["set-markers"] }));
    assert_eq!(s.invite(&lead, "member", json!({})).code(), "forbidden", "markers are part of a Member, and this Lead may not set any");
    assert_eq!(s.invite(&lead, "member", json!({ "minus": ["set-markers"], "plus": ["manage-security"] })).code(), "forbidden");
    let theirs = s.invite(&lead, "member", json!({ "minus": ["set-markers"] }));
    assert_eq!(theirs.json["invite"]["minus"], json!(["set-markers"]));
    assert_eq!(s.grant(&s.redeem(&theirs).cookie.unwrap())["minus"], json!(["set-markers"]));
}

#[test]
fn rights_are_changed_by_who_could_hand_them_out() {
    let s = Setup::new();
    let (ben, lead) = (s.joined(&s.owner, "member", json!({})), s.joined(&s.owner, "lead", json!({})));
    let id = s.grant_id(&ben);
    let link = s.w.connect(&ben, &s.aktion).expect("connected");
    let changed = s.change(&lead, &id, json!({ "plus": ["draw-area"], "minus": ["mark"] }));
    assert_eq!(changed.status, 200, "{:?}", changed.json);
    let grant = s.grant(&ben);
    assert_eq!((&grant["plus"], &grant["minus"], &grant["not_after"]), (&json!(["draw-area"]), &json!(["mark"]), &Value::Null));
    assert!(!s.w.app.akteure.is_open(&link), "the open connection still had the rights of before");
    // what is not named stays
    assert_eq!(s.change(&lead, &id, json!({ "plus": [] })).status, 200);
    assert_eq!((&s.grant(&ben)["plus"], &s.grant(&ben)["minus"]), (&json!([]), &json!(["mark"])));

    assert_eq!(s.change(&lead, &id, json!({ "plus": ["manage-aktion"] })).code(), "forbidden", "more than the Lead has");
    assert_eq!(s.change(&lead, &s.grant_id(&lead), json!({ "plus": [] })).code(), "forbidden", "one's own");
    assert_eq!(s.change(&s.owner, &s.grant_id(&s.owner), json!({ "plus": [] })).code(), "forbidden", "one's own");
    assert_eq!(s.change(&lead, &s.grant_id(&s.owner), json!({ "minus": ["read"] })).code(), "not_found");
    assert_eq!(s.change(&ben, &s.grant_id(&lead), json!({ "minus": ["read"] })).code(), "not_found", "who manages nobody learns nothing");
    let (stranger, _) = s.w.organisation("carla");
    assert_eq!(s.change(&stranger, &id, json!({ "plus": [] })).code(), "not_found");
    let log = s.w.get(&format!("/v6/audit?org={}", s.org), &s.owner).json.to_string();
    assert!(log.contains("grant.change"), "{log}");
}

#[test]
fn a_right_gets_an_end_and_loses_it_again() {
    let s = Setup::new();
    let ben = s.joined(&s.owner, "member", json!({}));
    let (id, now) = (s.grant_id(&ben), s.w.clock.get());
    assert_eq!(s.change(&s.owner, &id, json!({ "not_after": now })).code(), "invalid_request", "an end that has passed");
    assert_eq!(s.change(&s.owner, &id, json!({ "not_after": now + HOUR })).status, 200);
    assert_eq!(s.grant(&ben)["not_after"], now + HOUR);
    assert_eq!(s.change(&s.owner, &id, json!({ "not_after": null })).status, 200);
    s.w.advance(2 * HOUR);
    assert_eq!(s.grant(&ben)["not_after"], Value::Null);
    assert_eq!(s.change(&s.owner, &id, json!({ "not_after": s.w.clock.get() + HOUR })).status, 200);
    s.w.advance(HOUR);
    assert_eq!(s.grant(&ben), Value::Null);
    assert_eq!(s.change(&s.owner, &id, json!({ "not_after": null })).code(), "not_found", "what has ended is given anew, not woken up");
    assert_eq!(s.w.get(&format!("/v6/aktionen/{}/snapshot", s.aktion), &ben).code(), "not_found");
}

/// A second invitation gives more rights: the devices that are connected come back with them.
#[test]
fn rights_gained_reach_the_devices_that_are_connected() {
    let s = Setup::new();
    let ben = s.joined(&s.owner, "member", json!({}));
    let link = s.w.connect(&ben, &s.aktion).expect("connected");
    let more = s.invite(&s.owner, "lead", json!({}));
    assert_eq!(s.w.post("/v6/invites/redeem", json!({ "code": more.json["code"] }), Some(&ben)).status, 200);
    assert!(!s.w.app.akteure.is_open(&link));
}

/// Somebody who is removed must not come back, or bring others in, through a link they made while they could.
#[test]
fn an_invitation_is_worth_what_its_maker_may_hand_out_now() {
    let s = Setup::new();
    let lead = s.joined(&s.owner, "lead", json!({ "grant_hours": 10 }));
    let (first, second) = (s.invite(&lead, "member", json!({ "valid_hours": 5 })), s.invite(&lead, "member", json!({ "valid_hours": 5 })));
    let ends = s.grant(&lead)["not_after"].clone();
    let ben = s.redeem(&first).cookie.expect("joined");
    assert!(ends.is_u64() && s.grant(&ben)["not_after"] == ends, "not longer than the Lead themself");
    assert_eq!(s.end(&s.owner, &s.grant_id(&lead)).status, 200);
    assert_eq!(s.redeem(&second).code(), "invite_invalid");
    assert_eq!(s.w.get("/v6/me", &ben).json["grants"].as_array().unwrap().len(), 1, "who came in before stays");
}

#[test]
fn an_organisation_always_keeps_an_owner() {
    let s = Setup::new();
    let mine = s.grant_id(&s.owner);
    let owner_until = json!({ "role": "owner", "scope": { "kind": "organisation", "org": s.org }, "grant_hours": 5 });
    assert_eq!(s.w.post("/v6/invites", owner_until, Some(&s.owner)).code(), "invalid_request", "an owner does not run out");
    let (bernd, theirs) = s.second_owner();
    assert_eq!(s.change(&s.owner, &theirs, json!({ "minus": ["manage-people"] })).code(), "invalid_request");
    assert_eq!(s.change(&s.owner, &theirs, json!({ "not_after": s.w.clock.get() + HOUR })).code(), "invalid_request");
    // both remove each other in one moment: each was asked for while the other still was one
    let revoke = |id: &str| futures::executor::block_on(fm_directory::directory::grants::revoke(&s.w.app.db, id, s.w.clock.get())).unwrap();
    assert_eq!((revoke(&mine), revoke(&theirs)), (true, false));
    assert_eq!(s.end(&bernd, &theirs).code(), "conflict");
}

#[test]
fn an_owner_whose_account_is_shut_does_not_count() {
    let s = Setup::new();
    let (bernd, _) = s.second_owner();
    s.w.sql("UPDATE persons SET disabled_at = 1 WHERE id = ?", &s.w.who(&bernd));
    assert_eq!(s.end(&s.owner, &s.grant_id(&s.owner)).code(), "conflict");
}

/// A row written by a newer server: nothing is guessed, the right does not count.
#[test]
fn a_capability_nobody_knows_makes_the_right_worthless() {
    let s = Setup::new();
    let ben = s.joined(&s.owner, "member", json!({}));
    s.w.sql("UPDATE grants SET minus = 'read teleport' WHERE id = ?", &s.grant_id(&ben));
    assert_eq!(s.w.get("/v6/me", &ben).json["grants"], json!([]));
}
