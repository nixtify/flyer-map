//! What a stranger may cost others: guessing is braked without shutting anybody out, and nobody uses up the day of the whole account.
mod support;
use fm_directory::{
    directory::{quota, throttle},
    pieces,
};
use fm_host::{
    db::{stmt, Db},
    params,
};
use futures::{executor::block_on, future::join_all};
use serde_json::json;
use support::*;

const RIGHT: &str = "correct horse battery";
const WRONG: &str = "wrong wrong wrong";

fn sign_in(w: &World, handle: &str, password: &str, from: &str, cookies: Option<&str>) -> Reply {
    let body = json!({ "handle": handle, "password": password });
    w.call_with("POST", "/v6/session/password", Some(body), cookies, &[("cf-connecting-ip", from)])
}

/// The cookie that marks the device, without the session (as after signing out).
fn device_of(signed_in: &Reply) -> String {
    signed_in.cookies.split("; ").find(|c| c.starts_with("__Host-fm-device=")).expect("a device mark").to_string()
}

#[test]
fn strangers_cannot_shut_a_person_out_of_their_own_device() {
    let w = World::new();
    w.organisation("anna");
    let device = device_of(&sign_in(&w, "anna", RIGHT, "192.0.2.1", None));
    // from many places, so that only the name is what they have in common
    for n in 0..70 {
        sign_in(&w, "anna", WRONG, &format!("198.51.100.{n}"), None);
    }
    assert_eq!(sign_in(&w, "anna", RIGHT, "203.0.113.9", None).code(), "rate_limited", "an unknown device waits, else guessing had no end");
    assert_eq!(sign_in(&w, "anna", RIGHT, "203.0.113.9", Some(&device)).status, 200, "her own device does not");
}

#[test]
fn the_device_an_organisation_was_founded_on_is_known_too() {
    let w = World::new();
    let owner = json!({ "name": "Verein", "owner": { "handle": "anna", "password": RIGHT } });
    let founded = w.call_with("POST", "/v6/organisations", Some(owner), None, &[("x-setup-key", SETUP_KEY)]);
    for n in 0..70 {
        sign_in(&w, "anna", WRONG, &format!("198.51.100.{n}"), None);
    }
    assert_eq!(sign_in(&w, "anna", RIGHT, "192.0.2.1", Some(&device_of(&founded))).status, 200);
}

#[test]
fn many_devices_of_one_person_do_not_add_up_to_guessing_without_end() {
    let w = World::new();
    w.organisation("anna");
    let devices: Vec<String> = (0..10).map(|_| device_of(&sign_in(&w, "anna", RIGHT, "192.0.2.1", None))).collect();
    for device in &devices[..9] {
        for _ in 0..7 {
            sign_in(&w, "anna", WRONG, "192.0.2.1", Some(device));
        }
    }
    assert_eq!(sign_in(&w, "anna", RIGHT, "192.0.2.1", Some(&devices[9])).code(), "rate_limited");
}

#[test]
fn a_stranger_at_one_place_locks_the_name_only_there() {
    let w = World::new();
    w.organisation("anna");
    for _ in 0..20 {
        sign_in(&w, "anna", WRONG, "198.51.100.7", None);
    }
    assert_eq!(sign_in(&w, "anna", RIGHT, "198.51.100.7", None).code(), "rate_limited");
    assert_eq!(sign_in(&w, "anna", RIGHT, "192.0.2.1", None).status, 200);
}

#[test]
fn a_device_mark_gives_attempts_not_access() {
    let w = World::new();
    w.organisation("anna");
    let device = device_of(&sign_in(&w, "anna", RIGHT, "192.0.2.1", None));
    assert_eq!(w.get("/v6/me", &device).code(), "unauthorized");
    // its own brake: whoever took the device guesses no longer than anybody
    for _ in 0..8 {
        assert_eq!(sign_in(&w, "anna", WRONG, "192.0.2.1", Some(&device)).code(), "invalid_credentials");
    }
    assert_eq!(sign_in(&w, "anna", RIGHT, "192.0.2.1", Some(&device)).code(), "rate_limited");
}

/// It does not get past a name that is locked for strangers.
#[test]
fn a_device_mark_of_somebody_else_or_a_changed_one_is_none() {
    let w = World::new();
    w.organisation("anna");
    w.organisation("bernd");
    let device = device_of(&sign_in(&w, "anna", RIGHT, "192.0.2.1", None));
    for _ in 0..8 {
        sign_in(&w, "bernd", WRONG, "192.0.2.77", None);
    }
    let bernds = device_of(&sign_in(&w, "bernd", RIGHT, "192.0.2.1", None));
    let value = "__Host-fm-device=".len();
    let changed = format!("{}{}{}", &bernds[..value], if bernds[value..].starts_with('A') { 'B' } else { 'A' }, &bernds[value + 1..]);
    for mark in [&device, &changed] {
        assert_eq!(sign_in(&w, "bernd", RIGHT, "192.0.2.77", Some(mark)).code(), "rate_limited");
    }
    assert_eq!(sign_in(&w, "bernd", RIGHT, "192.0.2.77", Some(&bernds)).status, 200);
}

#[test]
fn trying_many_names_from_one_place_ends_too_and_an_account_of_ones_own_does_not_help() {
    let w = World::new();
    w.organisation("mallory");
    for n in 0..39 {
        assert_eq!(sign_in(&w, &format!("name{n}"), WRONG, "198.51.100.7", None).code(), "invalid_credentials");
    }
    assert_eq!(sign_in(&w, "mallory", RIGHT, "198.51.100.7", None).status, 200);
    assert_eq!(sign_in(&w, "name40", WRONG, "198.51.100.7", None).code(), "invalid_credentials", "the right one before it took no attempt");
    assert_eq!(sign_in(&w, "name41", WRONG, "198.51.100.7", None).code(), "rate_limited");
}

#[test]
fn the_addresses_of_one_ipv6_customer_are_one_place() {
    let w = World::new();
    w.organisation("anna");
    for n in 0..8 {
        sign_in(&w, "anna", WRONG, &format!("2001:db8:1:2::{n:x}"), None);
    }
    assert_eq!(sign_in(&w, "anna", RIGHT, "2001:db8:1:2:ffff::1", None).code(), "rate_limited");
    assert_eq!(sign_in(&w, "anna", RIGHT, "2001:db8:1:3::1", None).status, 200);
}

#[test]
fn what_no_longer_counts_is_forgotten() {
    let w = World::new();
    w.organisation("anna");
    sign_in(&w, "nobody", WRONG, "198.51.100.7", None);
    let rows = |w: &World| block_on(w.app.db.first(&stmt("SELECT count(*) AS n FROM throttle", params![]))).unwrap().unwrap()["n"].as_u64();
    assert_eq!(rows(&w), Some(3));
    w.advance(11 * 60_000);
    sign_in(&w, "anna", RIGHT, "192.0.2.1", None);
    assert_eq!(rows(&w), Some(0));
}

#[test]
fn only_who_may_draw_stores_a_piece_and_only_while_they_may() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let scope = json!({ "kind": "gruppe", "org": org, "aktion": aktion, "gruppe": "nord" });
    let store = |cookie: Option<&str>| {
        let mut request = fm_host::http::request::Request::new("PUT", &format!("{ORIGIN}/v7/pieces/x"));
        if let Some(c) = cookie {
            request = request.with_header("cookie", c);
        }
        let caller = block_on(fm_directory::auth::resolve(&w.app.db, &w.app.env, &request)).unwrap_or(None);
        pieces::may_store(caller.as_ref(), w.clock.get()).map_err(|f| f.code.status())
    };
    let (lead, member) = (w.guest(&owner, "lead", scope.clone()), w.guest(&owner, "member", scope));
    assert_eq!((store(None), store(Some(&member))), (Err(401), Err(403)));
    assert_eq!((store(Some(&owner)), store(Some(&lead))), (Ok(org.clone()), Ok(org)));
    let grant = w.get("/v6/me", &lead).json["grants"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(w.call("DELETE", &format!("/v6/grants/{grant}"), None, Some(&owner)).status, 200);
    assert_eq!(store(Some(&lead)), Err(403), "the right is taken back");
}

#[test]
fn a_day_has_only_so_many_pieces_for_a_person_and_for_an_organisation() {
    let w = World::new();
    let take = |person: &str, org: &str| block_on(pieces::take_one(&w.app.db, &w.app.env, person, org)).is_ok();
    for _ in 0..pieces::PER_PERSON {
        assert!(take("p1", "o1"));
    }
    assert!(!take("p1", "o1"), "one person");
    for n in pieces::PER_PERSON..pieces::PER_ORGANISATION {
        assert!(take(&format!("q{n}"), "o1"));
    }
    assert!(!take("p2", "o1"), "all of an Organisation together");
    assert!(take("p2", "o2"), "another one is not touched by it");
    w.advance(86_400_000);
    assert!(take("p1", "o1"), "a new day");
    assert!(block_on(quota::take(&w.app.db, "x", 1, 0)).unwrap() && !block_on(quota::take(&w.app.db, "x", 1, 1)).unwrap());
}

#[test]
fn the_right_password_forgives_the_wrong_ones_before_it() {
    let w = World::new();
    w.organisation("anna");
    for round in 0..3 {
        for _ in 0..7 {
            assert_eq!(sign_in(&w, "anna", WRONG, "192.0.2.1", None).code(), "invalid_credentials", "round {round}");
        }
        assert_eq!(sign_in(&w, "anna", RIGHT, "192.0.2.1", None).status, 200, "round {round}");
    }
}

/// After a lock the counting starts over: one more mistake is one mistake.
#[test]
fn a_lock_that_is_over_leaves_nothing_behind() {
    let w = World::new();
    w.organisation("anna");
    for _ in 0..8 {
        sign_in(&w, "anna", WRONG, "192.0.2.1", None);
    }
    assert_eq!(sign_in(&w, "anna", RIGHT, "192.0.2.1", None).code(), "rate_limited");
    w.advance(10 * 60_000 + 1);
    for _ in 0..7 {
        assert_eq!(sign_in(&w, "anna", WRONG, "192.0.2.1", None).code(), "invalid_credentials");
    }
    assert_eq!(sign_in(&w, "anna", RIGHT, "192.0.2.1", None).status, 200);
}

/// Each attempt counts before the password is looked at, not after: the derivation takes a while, and others come in meanwhile.
#[test]
fn so_many_attempts_at_once_get_no_further_than_one_after_the_other() {
    let w = World::new();
    w.organisation("anna");
    let at_once = |password: &str, times: usize| {
        let body = json!({ "handle": "anna", "password": password });
        let headers = [("cf-connecting-ip", "192.0.2.1")];
        let all = (0..times).map(|_| w.ask("POST", "/v6/session/password", Some(body.clone()), None, &headers));
        block_on(join_all(all))
    };
    assert!(at_once(RIGHT, 8).iter().all(|r| r.status == 200), "who knows the password is not held up");
    let wrong = at_once(WRONG, 30);
    assert_eq!(wrong.iter().filter(|r| r.code() == "invalid_credentials").count(), 8);
    assert_eq!(wrong.iter().filter(|r| r.code() == "rate_limited").count(), 22);
    assert_eq!(sign_in(&w, "anna", RIGHT, "192.0.2.1", None).code(), "rate_limited");
}

#[test]
fn an_attempt_of_the_window_before_gives_nothing_back_in_this_one() {
    let w = World::new();
    let (db, start) = (&w.app.db, w.clock.get());
    let take = |now: u64| block_on(throttle::take(db, &[("k", 2)], now)).unwrap();
    assert!(take(start));
    let later = start + throttle::WINDOW_MS + 1;
    assert!(take(later) && take(later), "a new window");
    block_on(db.batch(&[throttle::give_back_stmt("k", 2, start)])).unwrap();
    assert!(!take(later), "both failures of now still count");
    block_on(db.batch(&[throttle::give_back_stmt("k", 2, later)])).unwrap();
    assert!(take(later));
}
