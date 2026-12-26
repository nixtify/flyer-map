//! The link everybody collects with: always the same one, for those who may let people collect.
mod support;
use fm_directory::directory::invites;
use fm_host::db::{stmt, Db, Row};
use futures::executor::block_on;
use serde_json::{json, Value};
use support::*;

const DAY: u64 = 24 * 3_600_000;

struct Setup {
    w: World,
    owner: String,
    org: String,
    aktion: String,
}

impl Setup {
    fn new() -> Setup {
        let w = World::new();
        let (owner, org) = w.organisation("anna");
        let aktion = w.aktion(&owner, &org);
        Setup { w, owner, org, aktion }
    }
    fn path(&self) -> String {
        format!("/v6/aktionen/{}/abhollink", self.aktion)
    }
    fn ensure(&self, cookie: &str) -> Reply {
        self.w.post(&self.path(), json!({}), Some(cookie))
    }
    fn shown(&self, cookie: &str) -> Value {
        let reply = self.w.get(&self.path(), cookie);
        assert_eq!(reply.status, 200, "{:?}", reply.json);
        reply.json["abhollink"].clone()
    }
    fn redeem(&self, code: &str, cookie: Option<&str>) -> Reply {
        self.w.post("/v6/invites/redeem", json!({ "code": code }), cookie)
    }
    fn rows(&self, sql: &str) -> Vec<Row> {
        block_on(self.w.app.db.all(&stmt(sql, Vec::new()))).expect("the query")
    }
    fn count(&self, what: &str) -> u64 {
        self.rows(&format!("SELECT count(*) AS n FROM {what}"))[0]["n"].as_u64().expect("a number")
    }
    /// Somebody with an account who leads the Aktion, for so many hours or without an end.
    fn admin(&self, handle: &str, hours: Option<u64>) -> String {
        let (person, _) = self.w.organisation(handle);
        let made = self.w.post("/v6/invites", json!({ "role": "admin", "scope": self.whole(), "grant_hours": hours }), Some(&self.owner));
        assert_eq!(made.status, 201, "{:?}", made.json);
        let joined = self.redeem(made.json["code"].as_str().expect("a code"), Some(&person));
        assert_eq!(joined.status, 200, "{:?}", joined.json);
        person
    }
    fn whole(&self) -> Value {
        json!({ "kind": "aktion", "org": self.org, "aktion": self.aktion })
    }
}

fn code(link: &Value) -> String {
    link["code"].as_str().expect("a code").to_string()
}

#[test]
fn there_is_one_link_and_it_is_shown_again() {
    let s = Setup::new();
    assert_eq!(s.shown(&s.owner), Value::Null);
    let made = s.ensure(&s.owner);
    assert_eq!(made.status, 201, "{:?}", made.json);
    let link = made.json["abhollink"].clone();
    assert_eq!((link["invite"]["role"].as_str(), &link["invite"]["scope"], &link["invite"]["abhollink"]), (Some("helper"), &s.whole(), &json!(true)));
    let again = s.ensure(&s.owner);
    assert_eq!((again.status, &again.json["abhollink"]), (200, &link));
    // (who comes by now and then stays signed in)
    for _ in 0..4 {
        s.w.advance(22 * DAY);
        assert_eq!(s.shown(&s.owner), link);
    }
    // in the list of invitations it is one of them, without its code
    let list = s.w.get(&format!("/v6/invites?aktion={}", s.aktion), &s.owner).json;
    assert_eq!(list["invites"].as_array().map(Vec::len), Some(1));
    assert!(!list.to_string().contains(&code(&link)) && !list.to_string().contains("sealed"), "{list}");
    s.w.advance(3 * DAY);
    assert_eq!(s.shown(&s.owner), Value::Null, "it has run out");
    assert_ne!(code(&s.ensure(&s.owner).json["abhollink"]), code(&link));
}

#[test]
fn whoever_comes_with_it_collects_and_learns_nobodys_name() {
    let s = Setup::new();
    let link = code(&s.ensure(&s.owner).json["abhollink"]);
    let helper = s.redeem(&link, None).cookie.expect("a guest");
    let me = s.w.get("/v6/me", &helper).json;
    assert_eq!((me["grants"].as_array().map(Vec::len), &me["grants"][0]["role"], &me["grants"][0]["scope"]), (Some(1), &json!("helper"), &s.whole()));
    assert_ne!(s.w.get(&format!("/v6/aktionen/{}/people", s.aktion), &helper).status, 200);
    // nor do they hand the way in on from here
    for reply in [s.w.get(&s.path(), &helper), s.ensure(&helper)] {
        assert!(reply.status == 403 && !reply.json.to_string().contains(&link), "{:?}", reply.json);
    }
}

#[test]
fn opening_it_again_takes_no_second_place() {
    let s = Setup::new();
    let link = code(&s.ensure(&s.owner).json["abhollink"]);
    let helper = s.redeem(&link, None).cookie.expect("a guest");
    for _ in 0..3 {
        let again = s.redeem(&link, Some(&helper));
        assert_eq!((again.status, &again.json["aktion"]["id"], &again.json["grant_id"]), (200, &json!(s.aktion), &Value::Null));
    }
    assert_eq!(s.w.get("/v6/me", &helper).json["grants"].as_array().map(Vec::len), Some(1));
    assert_eq!(s.shown(&s.owner)["invite"]["uses"], 1);
    // somebody with another right here gets this one too
    let member = s.w.guest(&s.owner, "viewer", s.whole());
    assert!(s.redeem(&link, Some(&member)).json["grant_id"].is_string());
    assert_eq!(s.shown(&s.owner)["invite"]["uses"], 2);
}

#[test]
fn only_those_who_may_let_people_collect_everywhere_see_it() {
    let s = Setup::new();
    s.ensure(&s.owner);
    let lead = s.w.guest(&s.owner, "lead", json!({ "kind": "gruppe", "org": s.org, "aktion": s.aktion, "gruppe": "nord" }));
    let viewer = s.w.guest(&s.owner, "viewer", s.whole());
    let (stranger, _) = s.w.organisation("fremd");
    for (who, refused) in [(&lead, 404), (&viewer, 403), (&stranger, 404)] {
        assert_eq!((s.w.get(&s.path(), who).status, s.ensure(who).status), (refused, refused));
    }
    assert_eq!(s.w.get(&s.path(), "").status, 401);
}

#[test]
fn a_link_that_lets_nobody_in_is_not_shown() {
    let s = Setup::new();
    let withdrawn = s.ensure(&s.owner).json["abhollink"].clone();
    let id = withdrawn["invite"]["id"].as_str().expect("id").to_string();
    assert_eq!(s.w.call("DELETE", &format!("/v6/invites/{id}"), None, Some(&s.owner)).status, 200);
    assert_eq!(s.shown(&s.owner), Value::Null);
    assert_eq!(s.count("invites WHERE code_sealed IS NOT NULL"), 0, "a withdrawn code is not kept");
    assert_eq!(s.redeem(&code(&withdrawn), None).code(), "invite_invalid");
    let next = s.ensure(&s.owner).json["abhollink"].clone();
    // its maker may not let anybody in any more
    let id = next["invite"]["id"].as_str().expect("id").to_string();
    s.w.sql("UPDATE invites SET created_by = 'p_gone' WHERE id = ?", &id);
    assert_eq!(s.redeem(&code(&next), None).code(), "invite_invalid");
    assert_eq!(s.shown(&s.owner), Value::Null);
    let last = s.ensure(&s.owner).json["abhollink"].clone();
    assert_eq!(s.redeem(&code(&last), None).status, 200);
    // another code was set and the sealed one is of before
    let id = last["invite"]["id"].as_str().expect("id").to_string();
    s.w.sql("UPDATE invites SET code_hash = 'other' WHERE id = ?", &id);
    assert_eq!(s.shown(&s.owner), Value::Null);
}

#[test]
fn a_used_up_link_is_replaced() {
    let s = Setup::new();
    let first = s.ensure(&s.owner).json["abhollink"].clone();
    assert_eq!(s.redeem(&code(&first), None).status, 200);
    let id = first["invite"]["id"].as_str().expect("id").to_string();
    s.w.sql("UPDATE invites SET max_uses = uses WHERE id = ?", &id);
    assert_eq!(s.shown(&s.owner), Value::Null);
    let next = s.ensure(&s.owner);
    assert_eq!(next.status, 201, "{:?}", next.json);
    assert_ne!(code(&next.json["abhollink"]), code(&first));
    assert_eq!(s.shown(&s.owner), next.json["abhollink"]);
    // the old one gave up its code and was not withdrawn
    assert_eq!(s.count("invites WHERE code_sealed IS NULL AND revoked_at IS NULL"), 1);
}

#[test]
fn of_two_at_once_one_makes_the_link_and_both_show_it() {
    let s = Setup::new();
    s.w.app.db.waits.set(true);
    // with nothing there, and with one that has run out
    for made in 1..=2 {
        let path = s.path();
        let ask = || s.w.ask("POST", &path, Some(json!({})), Some(&s.owner), &[]);
        let (a, b) = block_on(futures::future::join(ask(), ask()));
        let mut status = [a.status, b.status];
        status.sort_unstable();
        assert_eq!(status, [200, 201], "{:?} {:?}", a.json, b.json);
        assert_eq!(a.json["abhollink"], b.json["abhollink"]);
        assert_eq!(s.count("invites WHERE code_sealed IS NOT NULL"), 1);
        assert_eq!((s.count("invites"), s.count("audit WHERE action = 'invite.create'")), (made, made));
        s.w.sql("UPDATE invites SET not_after = 1 WHERE id = ?", a.json["abhollink"]["invite"]["id"].as_str().expect("id"));
    }
}

#[test]
fn whoever_may_let_helpers_in_without_an_end_gets_the_same_link() {
    let s = Setup::new();
    let link = s.ensure(&s.owner).json["abhollink"].clone();
    let lasting = s.admin("bea", None);
    assert_eq!(s.shown(&lasting), link);
    let again = s.ensure(&lasting);
    assert_eq!((again.status, &again.json["abhollink"]), (200, &link));
    let for_now = s.admin("carl", Some(48));
    assert_eq!((s.w.get(&s.path(), &for_now).status, s.ensure(&for_now).status), (403, 403));
    // nor does a link serve whose maker's right has come to have an end
    let soon = s.w.clock.get() + DAY;
    s.w.sql(&format!("UPDATE grants SET not_after = {soon} WHERE role = 'owner' AND person_id = ?"), &s.w.who(&s.owner));
    assert_eq!(s.shown(&lasting), Value::Null);
    assert_eq!(s.ensure(&lasting).status, 201);
}

#[test]
fn a_maker_whose_right_ends_gives_no_second_right_on_reopening() {
    let s = Setup::new();
    let made = s.w.post("/v6/invites", json!({ "role": "helper", "scope": s.whole(), "max_uses": 5 }), Some(&s.owner));
    let link = made.json["code"].as_str().expect("a code").to_string();
    let soon = s.w.clock.get() + DAY;
    s.w.sql(&format!("UPDATE grants SET not_after = {soon} WHERE person_id = ?"), &s.w.who(&s.owner));
    let helper = s.redeem(&link, None).cookie.expect("a guest");
    for _ in 0..3 {
        let again = s.redeem(&link, Some(&helper));
        assert_eq!((again.status, &again.json["grant_id"]), (200, &Value::Null), "{:?}", again.json);
    }
    assert_eq!(s.w.get("/v6/me", &helper).json["grants"].as_array().map(Vec::len), Some(1));
    assert_eq!(s.rows("SELECT uses FROM invites")[0]["uses"], 1);
}

#[test]
fn the_code_is_in_no_log_and_not_in_the_audit() {
    let s = Setup::new();
    let shown = code(&s.ensure(&s.owner).json["abhollink"]);
    let plain = shown.replace('-', "");
    assert_eq!(s.redeem(&shown, None).status, 200);
    s.shown(&s.owner);
    let audit = serde_json::to_string(&s.rows("SELECT * FROM audit")).expect("json");
    let logs = s.w.logs.borrow().join("\n");
    assert!(audit.contains("invite.redeem") && !logs.is_empty());
    for text in [&audit, &logs] {
        assert!(!text.contains(&shown) && !text.contains(&plain), "{text}");
    }
}

#[test]
fn a_renewed_link_is_the_one_that_is_shown() {
    let s = Setup::new();
    let old = s.ensure(&s.owner).json["abhollink"].clone();
    let id = old["invite"]["id"].as_str().expect("an id").to_string();
    let renewed = s.w.post(&format!("/v6/invites/{id}/renew"), json!({}), Some(&s.owner));
    assert_eq!(renewed.status, 200, "{:?}", renewed.json);
    let now = s.shown(&s.owner);
    assert_eq!((&now["invite"]["id"], code(&now)), (&old["invite"]["id"], code(&renewed.json)));
    assert_ne!(code(&now), code(&old));
    assert_eq!(s.ensure(&s.owner).json["abhollink"], now, "nobody needs a second one");
    assert_ne!(s.redeem(&code(&old), None).status, 200);
    assert_eq!(s.redeem(&code(&now), None).status, 200);
}

/// Else the link on paper would be dead, and the new one with the right of whoever renewed it.
#[test]
fn a_right_that_ends_does_not_renew_it() {
    let s = Setup::new();
    let link = s.ensure(&s.owner).json["abhollink"].clone();
    let renew = |by: &str| s.w.post(&format!("/v6/invites/{}/renew", link["invite"]["id"].as_str().unwrap()), json!({}), Some(by)).status;
    assert_eq!(renew(&s.admin("bernd", Some(5))), 403);
    assert_eq!(s.shown(&s.owner), link);
    assert_eq!(renew(&s.admin("carla", None)), 200);
}

/// It gave up its code to another link at this very moment: there are not two.
#[test]
fn a_renewal_that_comes_too_late_brings_no_code_back() {
    let s = Setup::new();
    let link = s.ensure(&s.owner).json["abhollink"].clone();
    let id = link["invite"]["id"].as_str().unwrap();
    let before = block_on(invites::get(&s.w.app.db, id)).unwrap().unwrap();
    s.w.sql("UPDATE invites SET code_sealed = NULL WHERE id = ?", id);
    let to = invites::InviteRow { code_hash: "new".into(), ..before.clone() };
    assert_eq!(block_on(s.w.app.db.batch(&[invites::renew_stmt(&before.code_hash, &to)])).unwrap(), [1]);
    assert_eq!(s.count("invites WHERE code_hash = 'new' AND code_sealed IS NULL"), 1);
}

#[test]
fn it_holds_as_many_hours_as_asked() {
    let s = Setup::new();
    let made = s.w.post(&s.path(), json!({ "valid_hours": 2 }), Some(&s.owner));
    assert_eq!(made.json["abhollink"]["invite"]["not_after"], json!(s.w.clock.get() + 2 * 3_600_000), "{:?}", made.json);
    s.w.advance(2 * 3_600_000 - 1);
    assert_eq!(s.shown(&s.owner), made.json["abhollink"]);
    s.w.advance(1);
    assert_eq!(s.shown(&s.owner), Value::Null);
}

/// Not even a statement that forgets to ask can store a second one.
#[test]
fn the_database_itself_holds_one_per_aktion() {
    let s = Setup::new();
    s.ensure(&s.owner);
    let other = s.w.post("/v6/invites", json!({ "role": "helper", "scope": s.whole() }), Some(&s.owner)).json["invite"]["id"].as_str().expect("id").to_string();
    let seal = fm_host::db::stmt("UPDATE invites SET code_sealed = 'x' WHERE id = ?", fm_host::params![other]);
    assert!(futures::executor::block_on(fm_host::db::Db::batch(&s.w.app.db, &[seal])).is_err());
}
