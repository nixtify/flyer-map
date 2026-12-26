//! The link of a team in the wrong hands: a new code for it, and everybody back in by the new one if the lead wants that. And who was here when.
mod support;
use fm_directory::directory::{audit, grants, invites};
use fm_host::{db::Db, params};
use fm_identity::{AktionId, Grant, LaufId, OrgId, Role, Scope};
use futures::executor::block_on;
use serde_json::{json, Value};
use support::*;

const HOUR: u64 = 3_600_000;

struct Setup {
    w: World,
    owner: String,
    lead: String,
    org: String,
    aktion: String,
}

fn setup() -> Setup {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let lead = w.guest(&owner, "lead", json!({ "kind": "gruppe", "org": org, "aktion": aktion, "gruppe": "nord" }));
    Setup { w, owner, lead, org, aktion }
}

impl Setup {
    fn gruppe(&self, id: &str) -> Value {
        json!({ "kind": "gruppe", "org": self.org, "aktion": self.aktion, "gruppe": id })
    }
    fn link(&self, by: &str, role: &str, scope: Value) -> Reply {
        let made = self.w.post("/v6/invites", json!({ "role": role, "scope": scope, "label": "Nord", "max_uses": 2, "valid_hours": 10 }), Some(by));
        assert_eq!(made.status, 201, "{:?}", made.json);
        made
    }
    fn join(&self, link: &Reply) -> Reply {
        self.w.post("/v6/invites/redeem", json!({ "code": link.json["code"], "display_name": "Berta" }), None)
    }
    fn joined(&self, link: &Reply) -> String {
        self.join(link).cookie.expect("joined")
    }
    fn renew(&self, by: &str, link: &Reply, body: Value) -> Reply {
        self.w.post(&format!("/v6/invites/{}/renew", link.json["invite"]["id"].as_str().unwrap()), body, Some(by))
    }
    fn is_in(&self, cookie: &str) -> bool {
        !self.w.get("/v6/me", cookie).json["grants"].as_array().unwrap().is_empty()
    }
}

#[test]
fn the_old_link_is_dead_at_once_and_whoever_is_in_stays() {
    let s = setup();
    let old = s.link(&s.lead, "member", s.gruppe("nord"));
    let ben = s.joined(&old);
    let live = s.w.connect(&ben, &s.aktion).expect("connected");
    s.w.advance(HOUR);
    let new = s.renew(&s.lead, &old, json!({}));
    assert_eq!((new.status, new.json["out"].as_u64()), (200, Some(0)), "{:?}", new.json);
    assert_ne!(new.json["code"], old.json["code"]);
    assert!(new.json["invite"].get("code_hash").is_none());
    let (before, after) = (&old.json["invite"], &new.json["invite"]);
    assert_eq!((&after["id"], &after["label"], &after["max_uses"], &after["uses"]), (&before["id"], &before["label"], &before["max_uses"], &json!(0)));
    assert_eq!(after["not_after"], before["not_after"], "it ends when it would have");
    assert_eq!(s.join(&old).code(), "invite_invalid");
    assert!(s.is_in(&ben) && s.w.app.akteure.is_open(&live));
    assert_eq!((s.join(&new).status, s.join(&new).status), (200, 200), "all its places are there again");
    let audit = s.w.get(&format!("/v6/audit?org={}", s.org), &s.owner).json.to_string();
    assert!(audit.contains("invite.renew") && !audit.contains(&new.json["code"].as_str().unwrap().replace('-', "")));
}

/// Somebody was just redeeming the old code when it was renewed.
#[test]
fn a_place_is_not_taken_with_the_code_of_before() {
    let s = setup();
    let link = s.link(&s.lead, "member", s.gruppe("nord"));
    let id = link.json["invite"]["id"].as_str().unwrap();
    let row = || block_on(invites::get(&s.w.app.db, id)).unwrap().unwrap();
    let before = row();
    assert_eq!(s.renew(&s.lead, &link, json!({})).status, 200);
    let takes = |row: &invites::InviteRow| block_on(invites::take_place(&s.w.app.db, row, s.w.clock.get())).unwrap();
    assert!(!takes(&before) && takes(&row()));
    // nor is anybody in who had taken one just before: whoever is put out with the renewal would be left in
    let grant = Grant::new(Role::Member, serde_json::from_value(s.gruppe("nord")).unwrap());
    let (who, now) = (s.w.who(&s.owner), s.w.clock.get());
    let comes = |id: &str, row: &invites::InviteRow| block_on(s.w.app.db.batch(&[grants::insert_stmt(id, &who, &grant, None, Some(row), now)])).unwrap();
    assert_eq!((comes("g-1", &before), comes("g-2", &row())), (vec![0], vec![1]));
    // what did not happen is not in the log as done
    let event = audit::Event { actor: Some(&who), org: None, aktion: None, action: "invite.redeem", target: None, detail: None };
    let logged = |id: &str| audit::record_if_stmt(now, &event, "EXISTS (SELECT 1 FROM grants WHERE id = ?)", params![id]);
    assert_eq!(block_on(s.w.app.db.batch(&[logged("g-1"), logged("g-2")])).unwrap(), [0, 1]);
}

#[test]
fn everybody_joins_anew_but_the_lead_and_the_other_teams() {
    let s = setup();
    let earlier = s.link(&s.owner, "member", s.gruppe("nord"));
    let (link, sued) = (s.link(&s.owner, "member", s.gruppe("nord")), s.link(&s.owner, "member", s.gruppe("sued")));
    let (anna, ben, ole) = (s.joined(&earlier), s.joined(&link), s.joined(&sued));
    let vera = s.joined(&s.link(&s.lead, "viewer", s.gruppe("nord")));
    // the lead has come in by the members' link too
    assert_eq!(s.w.post("/v6/invites/redeem", json!({ "code": link.json["code"] }), Some(&s.lead)).status, 200);
    // Cem was there before there were links, Dora's time is over
    let (cem, dora) = (s.joined(&earlier), s.joined(&s.link(&s.owner, "member", s.gruppe("nord"))));
    s.w.sql("UPDATE grants SET invite_id = NULL WHERE person_id = ?", &s.w.who(&cem));
    s.w.sql("UPDATE grants SET not_after = 1 WHERE person_id = ?", &s.w.who(&dora));
    let live = [&anna, &ben, &ole].map(|who| s.w.connect(who, &s.aktion).expect("connected"));
    let new = s.renew(&s.lead, &link, json!({ "rejoin": true }));
    assert_eq!((new.status, new.json["out"].as_u64()), (200, Some(2)), "{:?}", new.json);
    assert_eq!([&anna, &ben, &ole].map(|who| s.is_in(who)), [false, false, true], "by whichever link they came");
    assert!(s.is_in(&vera) && s.is_in(&cem), "who came to look on was not asked to join anew");
    assert_eq!(live.map(|l| s.w.app.akteure.is_open(&l)), [false, false, true]);
    assert_eq!(s.w.get("/v6/me", &s.lead).json["grants"].as_array().unwrap().len(), 2);
    let back = s.w.post("/v6/invites/redeem", json!({ "code": new.json["code"] }), Some(&ben));
    assert!(back.status == 200 && s.is_in(&ben), "{:?}", back.json);
}

#[test]
fn only_who_may_hand_the_link_out_renews_it() {
    let s = setup();
    let (nord, sued) = (s.link(&s.owner, "member", s.gruppe("nord")), s.link(&s.owner, "member", s.gruppe("sued")));
    let ben = s.joined(&nord);
    let (stranger, _) = s.w.organisation("bernd");
    assert_eq!(s.renew(&s.lead, &sued, json!({})).code(), "forbidden");
    assert_eq!(s.renew(&stranger, &nord, json!({})).code(), "not_found");
    assert_eq!(s.renew(&ben, &nord, json!({})).code(), "forbidden");
    let theirs = s.link(&s.owner, "lead", s.gruppe("nord"));
    assert_eq!(s.renew(&s.lead, &theirs, json!({})).code(), "forbidden", "a Lead makes no Leads");
    assert_eq!(s.renew(&s.lead, &nord, json!({ "rejoin": "yes" })).code(), "invalid_request");
    let path = format!("/v6/invites/{}", nord.json["invite"]["id"].as_str().unwrap());
    assert_eq!(s.w.call("DELETE", &path, None, Some(&s.lead)).status, 200);
    assert_eq!(s.renew(&s.lead, &nord, json!({})).code(), "not_found", "a withdrawn one stays withdrawn");
    let owners = s.link(&s.owner, "owner", json!({ "kind": "organisation", "org": s.org }));
    assert_eq!(s.renew(&s.owner, &owners, json!({ "rejoin": true })).code(), "forbidden", "who runs the place is not put out by a link");
}

/// A link that has run out is renewed as well, and is then worth what the caller may hand out, not who made it first.
#[test]
fn a_renewed_link_is_the_callers() {
    let s = setup();
    let link = s.link(&s.lead, "member", s.gruppe("nord"));
    let grant = s.w.get("/v6/me", &s.lead).json["grants"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(s.w.call("DELETE", &format!("/v6/grants/{grant}"), None, Some(&s.owner)).status, 200);
    s.w.advance(11 * HOUR);
    assert_eq!(s.join(&link).code(), "invite_invalid");
    assert_eq!(s.renew(&s.owner, &link, json!({})).code(), "invalid_request", "how long, then?");
    let new = s.renew(&s.owner, &link, json!({ "valid_hours": 2 }));
    assert_eq!(new.json["invite"]["not_after"].as_u64(), Some(s.w.clock.get() + 2 * HOUR), "{:?}", new.json);
    assert_eq!(s.join(&new).status, 200, "{:?}", new.json);
}

/// Whoever lets guests into a Lauf manages nobody: they may change the link, but put no one out.
#[test]
fn a_member_renews_the_link_of_a_lauf_and_puts_nobody_out() {
    let s = setup();
    let berta = s.joined(&s.link(&s.owner, "member", s.gruppe("nord")));
    let scope = Scope::Lauf { org: OrgId::new(&s.org), aktion: AktionId::new(&s.aktion), lauf: LaufId::new("l1") };
    s.w.app.akteure.lets_in(Some(Grant::new(Role::Guest, scope.clone()).until(s.w.clock.get() + 24 * HOUR)));
    let link = s.link(&berta, "guest", json!(scope));
    let gast = s.joined(&link);
    assert_ne!(s.renew(&berta, &link, json!({ "rejoin": true })).status, 200);
    assert!(s.is_in(&gast) && s.join(&link).status == 200, "nothing happened");
    assert_eq!(s.renew(&berta, &link, json!({})).status, 200);
    assert!(s.is_in(&gast) && s.join(&link).status != 200);
}

#[test]
fn the_list_says_when_somebody_was_last_here() {
    let s = setup();
    let ben = s.joined(&s.link(&s.lead, "member", s.gruppe("nord")));
    let seen = |who: &str| {
        let people = s.w.get(&format!("/v6/aktionen/{}/people", s.aktion), &s.lead).json["people"].as_array().unwrap().clone();
        people.iter().find(|p| p["person_id"] == who).unwrap()["last_seen_at"].clone()
    };
    let who = s.w.who(&ben);
    s.w.advance(3 * HOUR + 7 * 60_000);
    let before = seen(&who).as_u64().expect("a time");
    let hour = |at: u64| at - at % HOUR;
    assert_eq!(before, s.w.clock.get() - 3 * HOUR - 7 * 60_000, "to the hour: nobody is watched");
    s.w.advance(3 * HOUR);
    s.w.get("/v6/me", &ben);
    assert_eq!(seen(&who).as_u64(), Some(hour(s.w.clock.get())));
    assert_eq!(s.w.post("/v6/session/logout", json!({}), Some(&ben)).status, 200);
    assert_eq!(seen(&who), Value::Null, "signed out: there is no device any more");
    let again = s.joined(&s.link(&s.lead, "member", s.gruppe("nord")));
    let who = s.w.who(&again);
    assert!(seen(&who).is_u64());
    s.w.sql("UPDATE sessions SET expires_at = 1 WHERE person_id = ?", &who);
    assert_eq!(seen(&who), Value::Null, "nor with a session that ran out");
}

/// Two renew at once: who comes second has read the code of before. Nothing of theirs happens.
#[test]
fn who_renews_second_changes_nothing() {
    let s = setup();
    let link = s.link(&s.owner, "member", s.gruppe("nord"));
    let ben = s.joined(&link);
    let id = link.json["invite"]["id"].as_str().unwrap();
    let row = || block_on(invites::get(&s.w.app.db, id)).unwrap().unwrap();
    let before = row();
    assert_eq!(s.renew(&s.lead, &link, json!({})).status, 200);
    let (first, now) = (row(), s.w.clock.get());
    let second = |old: &str, code: &str| {
        let to = invites::InviteRow { code_hash: code.into(), ..before.clone() };
        let scope = to.invite().unwrap().scope;
        let joined = grants::Joined { scope: &scope, role: Role::Member, keep: "nobody", now };
        block_on(s.w.app.db.batch(&[invites::renew_stmt(old, &to), grants::revoke_joined_stmt(&joined, &to)])).unwrap()
    };
    assert_eq!(second(&before.code_hash, "late"), [0, 0]);
    assert!(!block_on(invites::change(&s.w.app.db, &before, "late", None, None)).unwrap(), "nor does another name or end from before the renewal");
    assert!(row() == first && s.is_in(&ben));
    s.w.sql("UPDATE invites SET revoked_at = 1 WHERE id = ?", id);
    assert_eq!(second(&first.code_hash, "late"), [0, 0], "nor of one that was withdrawn");
    s.w.sql("UPDATE invites SET revoked_at = NULL WHERE id = ?", id);
    assert_eq!(second(&first.code_hash, "in time"), [1, 1]);
}

/// The same as the caller sees it.
#[test]
fn a_renewal_or_a_place_that_came_too_late_is_refused() {
    let s = setup();
    let link = s.link(&s.owner, "member", s.gruppe("nord"));
    let ben = s.joined(&link);
    let live = s.w.connect(&ben, &s.aktion).expect("connected");
    // (the database stands in for the other request)
    let run = |sql: &str| drop(block_on(s.w.app.db.batch(&[fm_host::db::stmt(sql, Vec::new())])).expect("the statement"));
    run("CREATE TRIGGER lost BEFORE UPDATE OF code_hash ON invites BEGIN SELECT RAISE(IGNORE); END");
    assert_eq!(s.renew(&s.lead, &link, json!({ "rejoin": true })).code(), "not_found");
    assert!(s.is_in(&ben) && s.w.app.akteure.is_open(&live));
    run("DROP TRIGGER lost");
    let audit = || s.w.get(&format!("/v6/audit?org={}", s.org), &s.owner).json.to_string();
    assert!(!audit().contains("invite.renew"));
    run("CREATE TRIGGER renewed AFTER UPDATE OF uses ON invites BEGIN UPDATE invites SET code_hash = 'other' WHERE id = NEW.id; END");
    let redeemed = audit().matches("invite.redeem").count();
    let late = s.join(&link);
    assert!(late.code() == "invite_invalid" && late.cookie.is_none(), "{:?}", late.json);
    assert_eq!(audit().matches("invite.redeem").count(), redeemed);
}
