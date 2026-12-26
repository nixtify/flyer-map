//! The link everybody collects with: always the same one, for those who may let people collect.
mod support;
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
        assert!(reply.status >= 400 && !reply.json.to_string().contains(&link), "{:?}", reply.json);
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
    for who in [&lead, &viewer, &stranger] {
        assert!(s.w.get(&s.path(), who).status >= 400 && s.ensure(who).status >= 400);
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
