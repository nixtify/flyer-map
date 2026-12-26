//! The picture that comes with a Meldung: who sees it, what it may be, and that it goes with it.
mod support;
use fm_directory::{api::meldungen::MAX_BILD, directory::meldungen as table};
use fm_host::{db::stmt, db::Db, params};
use futures::executor::block_on;
use serde_json::{json, Value};
use support::{meldungen::*, *};

const JPEG: &str = "/9j/4AAQSkZJRg==";

fn there(w: &World) -> u64 {
    block_on(w.app.db.first(&stmt("SELECT count(*) AS n FROM meldung_bilder", params![]))).unwrap().unwrap()["n"].as_u64().unwrap()
}

#[test]
fn who_manages_the_aktion_sees_it_and_nobody_else() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let member = w.guest(&owner, "member", json!({ "kind": "gruppe", "org": org, "aktion": aktion, "gruppe": "nord" }));
    let body = with(with(report("m1", &aktion), "bild", json!(JPEG)), "text", json!(""));
    assert_eq!(w.post("/v6/meldungen", body, Some(&member)).status, 201, "a picture says enough");
    assert_eq!(w.get("/v6/meldungen/m1", &owner).json["bild"], JPEG);
    assert_eq!(w.get("/v6/meldungen/m1", &member).json.get("bild"), None, "not even who sent it");
    assert!(!list(&w, &owner, &aktion).json.to_string().contains(JPEG), "the list does not carry it");
    assert_eq!(w.post("/v6/meldungen", report("m2", &aktion), Some(&member)).status, 201);
    assert_eq!(w.get("/v6/meldungen/m2", &owner).json["bild"], Value::Null);
}

#[test]
fn it_is_a_jpeg_and_not_too_large() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let send = |id: &str, bild: Value| w.post("/v6/meldungen", with(report(id, &aktion), "bild", bild), Some(&owner)).status;
    for wrong in ["PHN2Zz4=", "/9j/\"><script>", "data:image/jpeg;base64,/9j/", "/9j/=A", ""] {
        assert_eq!(send("x", json!(wrong)), 400, "{wrong}");
    }
    assert_eq!(send("x", json!(format!("/9j/{}", "A".repeat(MAX_BILD - 3)))), 400);
    // together with the largest log it still fits
    let most = with(report("m", &aktion), "log", json!("\"".repeat(fm_directory::api::meldungen::MAX_LOG)));
    let most = with(most, "bild", json!(format!("/9j/{}", "A".repeat(MAX_BILD - 4))));
    assert_eq!(w.post("/v6/meldungen", most, Some(&owner)).status, 201);
}

#[test]
fn it_goes_with_its_meldung_and_only_the_newest_are_kept() {
    let w = World::new();
    let (owner, org) = w.organisation("anna");
    let aktion = w.aktion(&owner, &org);
    let kept = table::BILDER as usize;
    for n in 0..kept + 2 {
        let row = row(format!("m{n:03}"), &aktion, w.clock.get() + n as u64);
        block_on(table::insert(&w.app.db, &row, None, Some(JPEG))).unwrap();
    }
    let bild = |n: usize| block_on(table::along(&w.app.db, &format!("m{n:03}"))).unwrap().bild;
    assert!(bild(0).is_none() && bild(1).is_none() && (2..kept + 2).all(|n| bild(n).is_some()));
    for n in 0..table::BILDER_OF_ALL as u64 {
        let row = row(format!("o{n:03}"), &format!("a{}", n % 10), w.clock.get() + 1_000 + n);
        block_on(table::insert(&w.app.db, &row, None, Some(JPEG))).unwrap();
    }
    assert_eq!(there(&w), u64::from(table::BILDER_OF_ALL), "and so many of all Aktionen together");
    w.clock.set(w.clock.get() + table::KEPT_MS + 10_000);
    block_on(table::sweep(&w.app.db, w.clock.get())).unwrap();
    assert_eq!(there(&w), 0, "none outlives its Meldung");
}
