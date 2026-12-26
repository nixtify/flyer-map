//! How often a request goes to the database. The Worker of a request may compute for 10 ms on the free plan (ARCHITEKTUR.md §5a), and each trip
//! costs some of that whatever it asks. A number that grows here is a request that gets slower: put what belongs together into one trip.
mod support;

use serde_json::json;
use support::World;

#[test]
fn a_request_goes_to_the_database_only_so_often() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let trips = |what: &str, r: support::Reply, status: u16, most: &str| {
        assert_eq!((r.status, r.trips.as_str()), (status, most), "{what}: {:?}", r.json);
        r
    };
    let sign_in = json!({ "handle": "anna", "password": "correct horse battery" });
    let invite = json!({ "role": "member", "scope": { "kind": "gruppe", "org": org, "aktion": aktion, "gruppe": "nord" } });

    trips("a stranger", w.call("GET", "/v6/me", None, None), 401, "0 q, 0 b");
    trips("who am I", w.get("/v6/me", &owner), 200, "2 q, 0 b");
    trips("to the Aktion", w.get(&format!("/v6/aktionen/{aktion}/snapshot"), &owner), 200, "2 q, 0 b");
    trips("the Aktionen", w.get("/v6/aktionen", &owner), 200, "2 q, 0 b");
    trips("a new Aktion", w.post("/v6/aktionen", json!({ "org_id": org, "name": "Winter" }), Some(&owner)), 201, "2 q, 1 b");
    let made = trips("an invitation", w.post("/v6/invites", invite, Some(&owner)), 201, "2 q, 1 b").json;
    let renew = format!("/v6/invites/{}/renew", made["invite"]["id"].as_str().expect("an id"));
    let code = trips("another code for it", w.post(&renew, json!({}), Some(&owner)), 200, "2 q, 1 b").json["code"].clone();
    trips("accepting it", w.post("/v6/invites/redeem", json!({ "code": code }), None), 200, "4 q, 5 b");
    trips("signing in", w.post("/v6/session/password", sign_in, None), 200, "3 q, 4 b");
    let report = json!({ "id": "m1", "aktion_id": aktion, "art": "idee", "text": "x", "version": "v", "geraet": "g" });
    trips("a report", w.post("/v6/meldungen", report, Some(&owner)), 201, "3 q, 3 b");
    trips("reading it", w.get("/v6/meldungen/m1", &owner), 200, "4 q, 0 b");
}

/// The session is kept alive while it is used, and that is written once a minute, not with every request.
#[test]
fn a_used_session_is_written_once_a_minute() {
    let w = World::new();
    let (owner, _) = w.organisation("anna");
    for (after, trips) in [(59_000, "2 q, 0 b"), (2_000, "2 q, 1 b"), (1_000, "2 q, 0 b")] {
        w.advance(after);
        assert_eq!(w.get("/v6/me", &owner).trips, trips, "after {after} ms");
    }
    // so used every day it does not end, long after the 30 days it was given at first
    for day in 0..40 {
        w.advance(86_400_000);
        assert_eq!(w.get("/v6/me", &owner).status, 200, "day {day}");
    }
}

#[test]
fn the_log_names_the_work_and_why_somebody_was_refused() {
    let w = World::new();
    let (owner, _) = w.organisation("anna");
    let last = |r: support::Reply| (r.status, serde_json::from_str::<serde_json::Value>(w.logs.borrow().last().unwrap()).unwrap());
    let (status, line) = last(w.get("/v6/aktionen/a_unknown/snapshot", &owner));
    assert_eq!((status, &line["code"], &line["db"]["queries"]), (404, &json!("not_found"), &json!(2)));
    let (status, line) = last(w.get("/v6/me", &owner));
    assert_eq!((status, &line["code"]), (200, &json!(null)));
}
