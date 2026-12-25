//! Guests of a Lauf, the directory's side: who asks the Akteur for them, what they get, and for how long.
mod support;

use fm_identity::{AktionId, Capability, Grant, LaufId, OrgId, Role, Scope};
use serde_json::{json, Value};
use support::*;

const HOUR: u64 = 3_600_000;

struct Setup {
    w: World,
    owner: String,
    /// A member of nord: manages nobody, starts Läufe.
    berta: String,
    lauf: Value,
    grant: Grant,
}

fn setup() -> Setup {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let berta = w.guest(&owner, "member", json!({ "kind": "gruppe", "org": org, "aktion": aktion, "gruppe": "nord" }));
    let lauf = json!({ "kind": "lauf", "org": org, "aktion": aktion, "lauf": "l1" });
    let grant = Grant::new(Role::Guest, Scope::Lauf { org: OrgId::new(&org), aktion: AktionId::new(&aktion), lauf: LaufId::new("l1") });
    // (the Akteur sets the end: `fm_rights::let_in`)
    let grant = grant.until(w.clock.get() + 24 * HOUR);
    w.app.akteure.lets_in(Some(grant.clone()));
    Setup { w, owner, berta, lauf, grant }
}

impl Setup {
    fn invite(&self, extra: Value) -> Reply {
        let mut body = json!({ "role": "guest", "scope": self.lauf, "max_uses": 5 });
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        self.w.post("/v6/invites", body, Some(&self.berta))
    }

    fn redeem(&self, made: &Reply) -> Reply {
        self.w.post("/v6/invites/redeem", json!({ "code": made.json["code"], "display_name": "Gast" }), None)
    }

    fn grants(&self, cookie: &str) -> Vec<Value> {
        self.w.get("/v6/me", cookie).json["grants"].as_array().unwrap().clone()
    }
}

#[test]
fn who_manages_nobody_lets_a_guest_into_a_lauf() {
    let s = setup();
    let made = s.invite(json!({}));
    assert_eq!(made.status, 201, "{:?}", made.json);
    let berta = s.w.who(&s.berta);
    assert_eq!(s.w.app.akteure.asked(), std::slice::from_ref(&berta), "the Akteur was asked about her");
    let joined = s.redeem(&made);
    assert_eq!(joined.status, 200, "{:?}", joined.json);
    assert_eq!(s.w.app.akteure.asked(), [berta], "and again about her, not about the guest");
    let guest = joined.cookie.unwrap();
    let held = s.grants(&guest);
    assert_eq!((held.len(), &held[0]["role"], &held[0]["scope"]), (1, &json!("guest"), &s.lauf));
    // into the Aktion of the Lauf, and of its people nothing
    let aktion = s.lauf["aktion"].as_str().unwrap();
    assert_eq!(s.w.get(&format!("/v6/aktionen/{aktion}/snapshot"), &guest).status, 200);
    assert_eq!(s.w.get(&format!("/v6/aktionen/{aktion}/people"), &guest).status, 403);
    // at most a day, whatever becomes of the Lauf
    s.w.advance(24 * HOUR + 1);
    assert_eq!(s.grants(&guest).len(), 0);
    assert_eq!(s.w.get(&format!("/v6/aktionen/{aktion}/snapshot"), &guest).status, 404);
}

#[test]
fn who_may_be_in_the_lauf_already_is_led_there_and_becomes_no_guest() {
    let s = setup();
    let made = s.invite(json!({ "max_uses": 1 }));
    let emil = s.w.guest(&s.owner, "member", json!({ "kind": "gruppe", "org": s.lauf["org"], "aktion": s.lauf["aktion"], "gruppe": "nord" }));
    s.w.app.akteure.may_join(&s.w.who(&emil));
    let redeem = |who: &str| s.w.post("/v6/invites/redeem", json!({ "code": made.json["code"] }), Some(who));
    // as often as they like: it takes no place and gives no grant
    for _ in 0..2 {
        let joined = redeem(&emil);
        assert_eq!((joined.status, &joined.json["lauf"], &joined.json["aktion"]["id"]), (200, &json!("l1"), &s.lauf["aktion"]), "{:?}", joined.json);
        assert_eq!((&joined.json["grant_id"], joined.cookie), (&Value::Null, None));
    }
    assert_eq!(s.grants(&emil).len(), 1, "only the one in nord");
    // a member the Lauf is not open to comes in as a guest, and takes the one place
    let frida = s.w.guest(&s.owner, "member", json!({ "kind": "gruppe", "org": s.lauf["org"], "aktion": s.lauf["aktion"], "gruppe": "sued" }));
    assert_eq!(redeem(&frida).status, 200);
    let held = s.grants(&frida);
    assert_eq!((held.len(), held.iter().filter(|g| g["role"] == "guest").count()), (2, 1));
    assert_eq!(redeem(&s.owner).code(), "invite_invalid", "the place is taken");
    // a link that was withdrawn leads nobody anywhere
    s.w.app.akteure.may_join(&s.w.who(&s.berta));
    let id = made.json["invite"]["id"].as_str().unwrap();
    assert_eq!(s.w.call("DELETE", &format!("/v6/invites/{id}"), None, Some(&s.berta)).status, 200);
    assert_eq!(redeem(&emil).code(), "invite_invalid");
}

#[test]
fn a_link_is_worth_nothing_once_the_lauf_lets_nobody_in() {
    let s = setup();
    let made = s.invite(json!({}));
    s.w.app.akteure.lets_in(None);
    assert_eq!(s.redeem(&made).code(), "invite_invalid");
    assert_eq!(s.invite(json!({})).code(), "forbidden");
    // that the Akteur does not answer is no answer
    s.w.app.akteure.set_down(true);
    assert_eq!((s.redeem(&made).status, s.invite(json!({})).status), (503, 503));
    s.w.app.akteure.set_down(false);
    s.w.app.akteure.lets_in(Some(s.grant.clone()));
    let joined = s.redeem(&made);
    assert_eq!(joined.status, 200, "no use was taken by a refusal: {:?}", joined.json);
}

#[test]
fn a_guest_gets_no_more_than_the_akteur_says_and_the_link_leaves_out() {
    let s = setup();
    let end = s.w.clock.get() + HOUR;
    s.w.app.akteure.lets_in(Some(Grant { minus: vec![Capability::SeeLocations], not_after: Some(end), ..s.grant.clone() }));
    let guest = s.redeem(&s.invite(json!({ "minus": ["write-messages", "see-locations"] }))).cookie.unwrap();
    let mut minus: Vec<String> = s.grants(&guest)[0]["minus"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().into()).collect();
    minus.sort();
    assert_eq!(minus, ["see-locations", "write-messages"]);
    s.w.advance(HOUR + 1);
    assert_eq!(s.grants(&guest).len(), 0, "ends with the right of who let them in");
    assert_eq!(s.invite(json!({ "plus": ["draw-area"] })).code(), "invalid_request", "nothing on top");
    assert_eq!(s.invite(json!({ "role": "member" })).code(), "invalid_request", "nor another role in a Lauf");
}

#[test]
fn a_stranger_asks_no_akteur() {
    let s = setup();
    let (stranger, _) = s.w.organisation("bernd");
    let body = json!({ "role": "guest", "scope": s.lauf });
    assert_eq!(s.w.post("/v6/invites", body.clone(), Some(&stranger)).code(), "not_found");
    assert_eq!(s.w.post("/v6/invites", body, None).code(), "unauthorized");
    assert!(s.w.app.akteure.asked().is_empty());
}

/// Berta manages no people, but what she handed out is hers to see, to change and to take back.
#[test]
fn an_invitation_is_its_makers_own() {
    let s = setup();
    let made = s.invite(json!({}));
    let theirs = s.w.post("/v6/invites", json!({ "role": "guest", "scope": s.lauf }), Some(&s.owner));
    let path = |r: &Reply| format!("/v6/invites/{}", r.json["invite"]["id"].as_str().unwrap());
    let listed = s.w.get(&format!("/v6/invites?aktion={}", s.lauf["aktion"].as_str().unwrap()), &s.berta).json["invites"].as_array().unwrap().clone();
    assert_eq!(listed.iter().map(|i| &i["id"]).collect::<Vec<_>>(), [&made.json["invite"]["id"]]);
    assert_eq!(listed[0]["scope"], s.lauf);
    assert_eq!(s.w.call("PATCH", &path(&made), Some(json!({ "label": "Treff" })), Some(&s.berta)).status, 200);
    assert_eq!(s.w.call("PATCH", &path(&theirs), Some(json!({ "label": "Treff" })), Some(&s.berta)).code(), "forbidden");
    assert_eq!(s.w.call("DELETE", &path(&theirs), None, Some(&s.berta)).code(), "forbidden");
    assert_eq!(s.w.call("DELETE", &path(&made), None, Some(&s.berta)).status, 200);
    assert_eq!(s.redeem(&made).code(), "invite_invalid");
}

/// Neither the link nor a change of the grant makes a guest for longer than a day.
#[test]
fn a_guest_stays_a_day_at_most_whatever_is_asked_for() {
    let s = setup();
    s.w.app.akteure.lets_in(Some(s.grant.clone()));
    let guest = s.redeem(&s.invite(json!({ "grant_hours": 8760, "valid_hours": 8760 }))).cookie.unwrap();
    let day = s.w.clock.get() + 24 * HOUR;
    let held = s.grants(&guest);
    assert_eq!(held[0]["not_after"].as_u64(), Some(day));
    let path = format!("/v6/grants/{}", held[0]["id"].as_str().unwrap());
    for ask in [json!({ "not_after": null }), json!({ "not_after": day + 365 * 24 * HOUR })] {
        assert_eq!(s.w.call("PATCH", &path, Some(ask), Some(&s.owner)).status, 200);
        assert_eq!(s.grants(&guest)[0]["not_after"].as_u64(), Some(day));
    }
    s.w.advance(24 * HOUR + 1);
    assert_eq!(s.grants(&guest).len(), 0);
}

#[test]
fn an_id_that_is_none_reaches_no_akteur() {
    let mut s = setup();
    s.lauf["lauf"] = json!("l1&x=/../push");
    assert_eq!(s.invite(json!({})).code(), "forbidden");
    assert!(s.w.app.akteure.asked().is_empty());
}

#[test]
fn a_guest_reports_a_fault_and_reads_no_reports() {
    let s = setup();
    let guest = s.redeem(&s.invite(json!({}))).cookie.unwrap();
    let aktion = s.lauf["aktion"].as_str().unwrap();
    let report = |id: &str| json!({ "id": id, "aktion_id": aktion, "art": "fehler", "text": "Karte leer", "version": "v", "geraet": "g" });
    assert_eq!(s.w.post("/v6/meldungen", report("m1"), Some(&guest)).status, 201);
    assert_eq!(s.w.get(&format!("/v6/meldungen?aktion={aktion}"), &guest).status, 403);
    assert_eq!(s.w.get("/v6/meldungen/m1", &guest).status, 403);
    s.w.advance(24 * HOUR + 1);
    assert_eq!(s.w.post("/v6/meldungen", report("m2"), Some(&guest)).status, 404, "the right is over");
}
