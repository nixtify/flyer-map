//! Reports from the app: who sends, who reads, how many, how long.
mod support;
use fm_directory::{
    api::meldungen as api,
    directory::{meldungen as table, quota},
};
use fm_host::db::{stmt, Db};
use fm_host::params;
use futures::executor::block_on;
use serde_json::{json, Value};
use support::*;

const DAY: u64 = 86_400_000;

fn report(id: &str, aktion: &str) -> Value {
    json!({ "id": id, "aktion_id": aktion, "art": "fehler", "text": "Nordstadt geht nicht auf", "version": "Version 41", "geraet": "Safari 18, iOS", "log": "{\"events\":[]}" })
}

fn with(mut body: Value, key: &str, value: Value) -> Value {
    body[key] = value;
    body
}

fn gruppe(org: &str, aktion: &str) -> Value {
    json!({ "kind": "gruppe", "org": org, "aktion": aktion, "gruppe": "nord" })
}

fn list(w: &World, cookie: &str, aktion: &str) -> Reply {
    w.get(&format!("/v6/meldungen?aktion={aktion}"), cookie)
}

fn count(w: &World, from: &str) -> u64 {
    block_on(w.app.db.first(&stmt(format!("SELECT count(*) AS n FROM {from}"), params![]))).unwrap().unwrap()["n"].as_u64().unwrap()
}

fn rows(w: &World) -> u64 {
    count(w, "meldungen")
}

fn row(id: String, aktion: &str, at: u64) -> table::MeldungRow {
    let (art, text, version, geraet) = ("idee".into(), "x".into(), "v".into(), "g".into());
    table::MeldungRow { id, aktion_id: aktion.into(), at, written_at: 0, art, text, version, geraet, done_at: None }
}

#[test]
fn a_member_reports_and_the_leitung_reads_and_ticks_off() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let member = w.guest(&owner, "member", gruppe(&org, &aktion));
    // somebody who runs an Aktion has an account
    let (admin, _) = w.organisation("bernd");
    let invite = w.post("/v6/invites", json!({ "role": "admin", "scope": { "kind": "aktion", "org": org, "aktion": aktion } }), Some(&owner));
    assert_eq!(w.post("/v6/invites/redeem", json!({ "code": invite.json["code"] }), Some(&admin)).status, 200);
    assert_eq!(w.post("/v6/meldungen", report("m1", &aktion), Some(&member)).status, 201);
    for reader in [&owner, &admin] {
        let seen = list(&w, reader, &aktion).json;
        assert_eq!(seen["meldungen"][0]["text"], "Nordstadt geht nicht auf");
        assert!(seen["meldungen"][0].get("log").is_none(), "the list comes without the logs");
        assert_eq!(w.get("/v6/meldungen/m1", reader).json["log"], "{\"events\":[]}");
    }
    let done = |yes: bool| w.call("PATCH", "/v6/meldungen/m1", Some(json!({ "done": yes })), Some(&admin)).json["meldung"]["done_at"].clone();
    assert_eq!(done(true), w.clock.get());
    assert_eq!(list(&w, &owner, &aktion).json["meldungen"][0]["done_at"], w.clock.get());
    assert_eq!(done(false), Value::Null);
}

#[test]
fn nobody_else_reads_or_ticks_off() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let scope = gruppe(&org, &aktion);
    let (lead, member, viewer) = (w.guest(&owner, "lead", scope.clone()), w.guest(&owner, "member", scope.clone()), w.guest(&owner, "viewer", scope));
    // sees everything in the Aktion, and still not this
    let watcher = w.guest(&owner, "viewer", json!({ "kind": "aktion", "org": org, "aktion": aktion }));
    let (stranger, _) = w.organisation("bernd");
    w.post("/v6/meldungen", report("m1", &aktion), Some(&member));
    let status = |cookie: Option<&str>| {
        [
            w.call("GET", &format!("/v6/meldungen?aktion={aktion}"), None, cookie).status,
            w.call("GET", "/v6/meldungen/m1", None, cookie).status,
            w.call("PATCH", "/v6/meldungen/m1", Some(json!({ "done": true })), cookie).status,
        ]
    };
    for inside in [&lead, &member, &viewer, &watcher] {
        assert_eq!(status(Some(inside)), [403; 3], "also not what they reported themselves");
    }
    assert_eq!(status(Some(&stranger)), [404; 3], "a stranger does not learn that it is there");
    assert_eq!(status(None), [401; 3]);
    assert_eq!(w.get("/v6/meldungen/m1", &owner).json["meldung"]["done_at"], Value::Null);
}

#[test]
fn only_who_may_enter_the_aktion_reports_there() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let member = w.guest(&owner, "member", gruppe(&org, &aktion));
    let (stranger, _) = w.organisation("bernd");
    let send = |cookie: Option<&str>| w.post("/v6/meldungen", report("m1", &aktion), cookie).status;
    assert_eq!((send(None), send(Some(&stranger))), (401, 404));
    let foreign = w.call_with("POST", "/v6/meldungen", Some(report("m1", &aktion)), Some(&member), &[("origin", "https://evil.test")]);
    assert_eq!(foreign.code(), "cross_origin");
    let grant = w.get("/v6/me", &member).json["grants"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(w.call("DELETE", &format!("/v6/grants/{grant}"), None, Some(&owner)).status, 200);
    assert_eq!(send(Some(&member)), 404, "the right was taken back");
    assert_eq!(rows(&w), 0);
}

#[test]
fn what_is_malformed_or_too_large_is_refused_and_costs_nothing() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let good = || report("m1", &aktion);
    for (key, value) in [
        ("id", json!("a b")),
        ("id", json!("x".repeat(81))),
        ("art", json!("lob")),
        ("text", json!("  ")),
        ("text", json!("x".repeat(api::MAX_TEXT + 1))),
        ("log", json!("x".repeat(api::MAX_LOG + 1))),
        ("log", json!("€".repeat(api::MAX_LOG / 3 + 1))),
        ("log", json!({ "events": [] })),
        ("geraet", json!("x".repeat(121))),
        ("written_at", json!("gestern")),
    ] {
        assert_eq!(w.post("/v6/meldungen", with(good(), key, value), Some(&owner)).status, 400, "{key}");
    }
    assert_eq!(w.post("/v6/meldungen", with(good(), "log", json!("x".repeat(3 * api::MAX_LOG))), Some(&owner)).status, 413);
    assert_eq!(rows(&w), 0);
    // a log of nothing but quotation marks is twice as long on its way and still fits
    let largest = with(with(good(), "log", json!("\"".repeat(api::MAX_LOG))), "text", json!("ü".repeat(api::MAX_TEXT)));
    for n in 0..api::PER_DEVICE {
        assert_eq!(w.post("/v6/meldungen", with(largest.clone(), "id", json!(format!("m{n}"))), Some(&owner)).status, 201);
    }
}

#[test]
fn sent_again_it_is_there_once_and_counts_once() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    for _ in 0..20 {
        assert_eq!(w.post("/v6/meldungen", report("m1", &aktion), Some(&owner)).status, 201);
    }
    assert_eq!(rows(&w), 1);
    let elsewhere = w.post("/v6/meldungen", report("m1", &w.aktion(&owner, &org)), Some(&owner));
    assert_eq!(elsewhere.code(), "conflict", "it would not be there, so it must not look as if it were");
    for n in 2..=api::PER_DEVICE {
        assert_eq!(w.post("/v6/meldungen", report(&format!("m{n}"), &aktion), Some(&owner)).status, 201);
    }
}

#[test]
fn a_day_has_only_so_many_for_a_device_a_person_and_an_aktion() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let n = std::cell::Cell::new(0);
    let send = |cookie: &str, aktion: &str| {
        n.set(n.get() + 1);
        w.post("/v6/meldungen", report(&format!("m{}", n.get()), aktion), Some(cookie)).status
    };
    // how many get through until the first refusal
    let through = |cookie: &str| (0..100).take_while(|_| send(cookie, &aktion) == 201).count() as u32;
    let device = || w.post("/v6/session/password", json!({ "handle": "anna", "password": "correct horse battery" }), None).cookie.unwrap();
    assert_eq!(through(&owner), api::PER_DEVICE, "one device");
    assert_eq!(through(&device()), api::PER_PERSON - api::PER_DEVICE, "a second device of the same person");
    assert_eq!(through(&device()), 0, "a third one does not help");
    let mut all = api::PER_PERSON;
    while all < api::PER_AKTION {
        all += through(&w.guest(&owner, "viewer", gruppe(&org, &aktion)));
    }
    assert_eq!(all, api::PER_AKTION);
    let late = w.guest(&owner, "member", gruppe(&org, &aktion));
    assert_eq!(through(&late), 0, "all of the Aktion together");
    let (other, org2) = w.organisation("bernd");
    assert_eq!(send(&other, &w.aktion(&other, &org2)), 201, "another Aktion is not touched by it");
    w.advance(DAY);
    assert_eq!(through(&late), api::PER_DEVICE, "a new day");
}

#[test]
fn a_refused_report_does_not_count_against_the_others() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let n = std::cell::Cell::new(0);
    let send = |cookie: &str| {
        n.set(n.get() + 1);
        w.post("/v6/meldungen", report(&format!("m{}", n.get()), &aktion), Some(cookie))
    };
    for _ in 0..api::PER_DEVICE {
        assert_eq!(send(&owner).status, 201);
    }
    for _ in 0..api::PER_AKTION {
        let refused = send(&owner);
        assert_eq!((refused.status, refused.code()), (429, "rate_limited"), "this device is full");
    }
    assert_eq!(count(&w, "quota WHERE key LIKE 'meldung|%' AND used = 5"), 3, "device, person and Aktion");
    assert_eq!(send(&w.guest(&owner, "member", gruppe(&org, &aktion))).status, 201, "the Aktion is still open");
    assert_eq!(rows(&w), u64::from(api::PER_DEVICE) + 1);
}

#[test]
fn after_ninety_days_it_is_gone() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    w.post("/v6/meldungen", report("m1", &aktion), Some(&owner));
    // so that the session outlives the wait
    for _ in 0..9 {
        w.advance(10 * DAY);
        assert_eq!(list(&w, &owner, &aktion).json["meldungen"].as_array().unwrap().len(), 1);
    }
    w.advance(1);
    assert_eq!(list(&w, &owner, &aktion).json["meldungen"], json!([]));
    assert_eq!(w.get("/v6/meldungen/m1", &owner).status, 404, "not shown any more, even before it is deleted");
    assert_eq!(rows(&w), 1);
    w.guest(&owner, "viewer", gruppe(&org, &aktion));
    assert_eq!(rows(&w), 0, "somebody signing in is enough to delete it");
}

#[test]
fn only_the_newest_keep_their_log_and_the_list_goes_on_page_by_page() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let kept = table::LOGS as usize;
    for n in 0..kept + 5 {
        // several at the same moment: the pages must not lose one between them
        let row = row(format!("m{n:03}"), &aktion, w.clock.get() - 1000 + (n / 7) as u64);
        block_on(table::insert(&w.app.db, &row, Some("{}"))).unwrap();
    }
    let log = |n: usize| block_on(table::log_of(&w.app.db, &format!("m{n:03}"))).unwrap();
    assert!((0..5).all(|n| log(n).is_none()) && (5..kept + 5).all(|n| log(n).is_some()));
    let (mut ids, mut next) = (Vec::new(), String::new());
    loop {
        let page = w.get(&format!("/v6/meldungen?aktion={aktion}{next}"), &owner).json;
        ids.extend(page["meldungen"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_string()));
        match page["next"].as_str() {
            Some(n) => next = format!("&before={n}"),
            None => break,
        }
    }
    let newest_first: Vec<String> = (0..kept + 5).rev().map(|n| format!("m{n:03}")).collect();
    assert_eq!(ids, newest_first);
}

#[test]
fn what_is_open_comes_first_however_old_it_is() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    for n in 0..120 {
        // the oldest five are open
        block_on(table::insert(&w.app.db, &row(format!("m{n:03}"), &aktion, w.clock.get() - 1000 + n), None)).unwrap();
        if n >= 5 {
            block_on(table::set_done(&w.app.db, &format!("m{n:03}"), Some(n))).unwrap();
        }
    }
    let ids = |page: &Value| page["meldungen"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let first = list(&w, &owner, &aktion).json;
    assert_eq!(ids(&first)[..7], ["m004", "m003", "m002", "m001", "m000", "m119", "m118"]);
    let second = w.get(&format!("/v6/meldungen?aktion={aktion}&before={}", first["next"].as_str().unwrap()), &owner).json;
    assert_eq!((ids(&second).len(), ids(&second)[0].as_str(), second["next"].is_null()), (20, "m024", true));
    for wrong in ["", "1", "2.5.m001", "0.x.m001"] {
        assert_eq!(w.get(&format!("/v6/meldungen?aktion={aktion}&before={wrong}"), &owner).status, 400, "{wrong}");
    }
    let plan = block_on(
        w.app.db.all(&stmt(format!("EXPLAIN QUERY PLAN SELECT id {}", table::PAGE), params![aktion.as_str(), 0u32, 0u32, 0u32, 1u32, 1u32, "", 100u32])),
    )
    .unwrap();
    let plan = serde_json::to_string(&plan).unwrap();
    assert!(plan.contains("meldungen_open_first") && !plan.contains("TEMP B-TREE"), "a page must not sort all of them: {plan}");
}

#[test]
fn all_aktionen_together_keep_only_so_many_logs() {
    let w = World::new();
    let all = table::LOGS_OF_ALL as usize;
    for n in 0..all + 5 {
        let row = row(format!("m{n:04}"), &format!("a{}", n % 10), n as u64);
        block_on(table::insert(&w.app.db, &row, Some("{}"))).unwrap();
    }
    let plan = block_on(w.app.db.all(&stmt(format!("EXPLAIN QUERY PLAN {}", table::BARE_OF_ALL), params![table::LOGS_OF_ALL]))).unwrap();
    let plan = serde_json::to_string(&plan).unwrap();
    assert!(plan.contains("meldungen_at") && !plan.contains("TEMP B-TREE"), "a report must not read the whole table: {plan}");
    assert_eq!(count(&w, "meldungen WHERE log IS NOT NULL"), all as u64);
    assert_eq!(count(&w, "meldungen WHERE log IS NULL AND id < 'm0005'"), 5, "the oldest gave theirs up");
}

#[test]
fn from_the_next_day_on_nothing_tells_who_reported() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    w.post("/v6/meldungen", report("m1", &aktion), Some(&owner));
    block_on(quota::take(&w.app.db, "pieces|anna", 5, w.clock.get())).unwrap();
    let sign_in = || w.guest(&owner, "viewer", gruppe(&org, &aktion));
    sign_in();
    assert_eq!(count(&w, "quota"), 4, "today they still count");
    w.advance(DAY);
    sign_in();
    assert_eq!(count(&w, "quota WHERE key LIKE 'meldung%'"), 0);
    assert_eq!(count(&w, "quota"), 1, "what counts something else is not touched");
}

#[test]
fn signing_in_does_not_depend_on_the_sweep() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    for n in 0..150 {
        block_on(table::insert(&w.app.db, &row(format!("m{n}"), &aktion, 0), None)).unwrap();
    }
    w.guest(&owner, "viewer", gruppe(&org, &aktion));
    assert_eq!(rows(&w), 50, "a long pause is not paid for by one person");
    block_on(w.app.db.batch(&[stmt("DROP TABLE meldungen", params![])])).unwrap();
    w.guest(&owner, "viewer", gruppe(&org, &aktion));
    assert!(w.logs.borrow().iter().any(|l| l.contains("meldungen not swept")));
}

#[test]
fn it_was_not_written_later_than_it_came_and_nothing_of_it_is_logged() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let now = w.clock.get();
    w.post("/v6/meldungen", with(report("m1", &aktion), "written_at", json!(now + DAY)), Some(&owner));
    w.post("/v6/meldungen", with(report("m2", &aktion), "written_at", json!(now - DAY)), Some(&owner));
    let at = |id: &str| w.get(&format!("/v6/meldungen/{id}"), &owner).json["meldung"]["written_at"].as_u64().unwrap();
    assert_eq!((at("m1"), at("m2")), (now, now - DAY));
    let audit = w.get(&format!("/v6/audit?org={org}"), &owner).json.to_string();
    let said = w.logs.borrow().join("\n") + &audit;
    assert!(!said.contains("Nordstadt") && !said.contains("events") && !said.contains("/v6/meldungen/m1"), "{said}");
}

#[test]
fn once_a_day_all_that_is_over_goes_without_anybody_signing_in() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let now = w.clock.get();
    for n in 0..1_200 {
        block_on(table::insert(&w.app.db, &row(format!("old{n}"), &aktion, now - table::KEPT_MS - 1), None)).unwrap();
    }
    block_on(table::insert(&w.app.db, &row("new".into(), &aktion, now - table::KEPT_MS), None)).unwrap();
    block_on(w.app.daily());
    assert_eq!((rows(&w), count(&w, "meldungen WHERE id = 'new'")), (1, 1));
    assert!(w.logs.borrow().last().unwrap().contains("\"meldungen\":1200"), "the log says how many, and nothing about them");
    block_on(w.app.db.batch(&[stmt("DROP TABLE meldungen", params![])])).unwrap();
    block_on(w.app.daily());
    assert!(w.errors().last().unwrap().contains("daily"), "and says so when it did not work");
}
