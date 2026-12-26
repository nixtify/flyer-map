//! What a person may no longer see leaves the device, and what overtakes what on the way does not confuse it: snapshots, pages of sheets and the feed
//! are answers to separate questions.
mod rig;

use fm_client::Do;
use fm_domain::{Art, Body, Status};
use fm_protocol::{ClientMsg, ServerMsg};
use fm_testkit::*;
use rig::Rig;

/// A Gebiet that is taken from her Gruppe while her phone is away: she may not even be told, and the device still learns that it holds too much.
#[test]
fn a_gebiet_that_left_her_sight_while_she_was_away_is_gone() {
    let mut rig = Rig::live(anna());
    let h = |group: Option<&str>, rev| {
        let body = area("h", Art::Abholen, None, None, square(0, 2), rev);
        group.map_or(body.clone(), |g| fm_testkit::collected_by(body, g))
    };
    rig.other(&admin(), h(Some("nord"), 1));
    rig.beat();
    rig.bring();
    assert!(rig.device.world().gebiet(&gebiet("h")).is_some());
    rig.drop_connection();
    rig.other(&admin(), h(None, 2));
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.is_live() && rig.device.world().gebiet(&gebiet("h")).is_none());
}

/// The rules of sight changed with an update: the copy an older app stored is made anew once, though nothing in the log says so.
#[test]
fn a_copy_made_by_older_rules_of_sight_is_made_anew() {
    let mut rig = Rig::live(anna());
    rig.drop_connection();
    let old = rig.disk.1.as_mut().expect("a stored copy");
    old.sight = 0;
    old.world.gebiete.remove(&gebiet("a2"));
    rig.restart();
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.is_live() && rig.device.world().gebiet(&gebiet("a2")).is_some());
    rig.drop_connection();
    rig.tick(60_000);
    assert!(!rig.wants_snapshot && rig.device.is_live(), "once");
}

/// An app of before, still running after the server was updated, dropped what it did not know of a Lauf and stored the rest: made anew once.
#[test]
fn a_copy_written_by_an_app_of_before_is_made_anew() {
    let mut rig = Rig::live(anna());
    let rahmen = fm_domain::RahmenIn { einsammeln: fm_domain::Stand::Geplant, ..fm_domain::RahmenIn::of(&Default::default()) };
    rig.other(&admin(), fm_domain::Body::Rahmen { rahmen });
    rig.other(&admin(), run_start("l1", "a1"));
    rig.now += 60_000;
    rig.other(&admin(), fm_domain::Body::RunUpdate { id: fm_domain::LaufId::new("l1"), persons: Some(9), join: None, paused: None, at: None });
    rig.beat();
    rig.drop_connection();
    let whole = rig.device.world().clone();
    let mut old = serde_json::to_value(rig.disk.1.as_ref().expect("a stored copy")).expect("JSON");
    old["form"] = 1.into();
    old["world"].as_object_mut().expect("a world").remove("rahmen");
    old["world"]["laeufe"]["l1"].as_object_mut().expect("a Lauf").remove("uhr");
    rig.disk.1 = Some(serde_json::from_value(old).expect("readable"));
    rig.restart();
    assert_ne!(rig.device.world(), &whole);
    rig.tick(60_000);
    rig.bring();
    assert_eq!(rig.device.world(), &whole);
}

/// The same for the length of the streets in a Gebiet, which came with form 6: without it no sum could be said on that device.
#[test]
fn a_map_kept_without_its_streets_is_fetched_anew() {
    let mut rig = Rig::live(anna());
    let held = rig.server.world().gebiet(&gebiet("a1")).expect("a Gebiet").clone();
    let pins = fm_domain::map::cells_of(&held.ring).expect("cells").into_iter().map(|cell| fm_domain::map::Pin { cell, name: "ab".repeat(32) }).collect();
    let map = fm_domain::map::MapPins { pins, engine: "t".into(), houses: 3, streets_m: Some(1_234) };
    rig.other(&admin(), fm_domain::Body::MapPin { gebiet: held.id, base_rev: held.rev, map });
    rig.beat();
    rig.drop_connection();
    let streets = |rig: &Rig| rig.device.world().gebiet(&gebiet("a1")).and_then(|g| g.map.as_ref()).expect("a map").streets_m;
    assert_eq!(streets(&rig), Some(1_234));
    // the app of before left it out
    let mut old = serde_json::to_value(rig.disk.1.as_ref().expect("a stored copy")).expect("JSON");
    old["form"] = 5.into();
    old["world"]["gebiete"]["a1"]["value"]["map"].as_object_mut().expect("a map").remove("streets_m");
    rig.disk.1 = Some(serde_json::from_value(old).expect("readable"));
    rig.restart();
    assert_eq!(streets(&rig), None);
    rig.tick(60_000);
    rig.bring();
    assert_eq!(streets(&rig), Some(1_234));
}

/// A page read while the Gebiet was hers for a moment, and overtaken by the news that it is not, is not kept.
#[test]
fn a_page_overtaken_by_the_loss_of_the_gebiet_is_dropped() {
    let mut rig = Rig::live(anna());
    let dos = rig.device.open(&blatt("a2"), rig.now);
    rig.run(dos);
    rig.wants_sheets.clear();
    rig.drop_connection();
    let given = |group: &str, rev| area("a2", Art::Austeilen, Some(group), None, square(1, 0), rev);
    rig.other(&admin(), given("nord", 1));
    let page = rig.page(&blatt("a2")).expect("hers for a moment");
    rig.other(&admin(), given("sued", 2));
    rig.beat();
    rig.tick(1_000);
    assert!(rig.device.is_live(), "she heard of both");
    let dos = rig.device.got_sheet(page, rig.now);
    rig.run(dos);
    assert!(rig.device.opened().is_empty(), "{:?}", rig.device.opened());
}

/// The feed says from where it continues. A device whose copy ends earlier (an older snapshot arrived after newer entries) asks for the rest
/// instead of stepping over it.
#[test]
fn a_gap_in_the_feed_is_asked_for() {
    let mut rig = Rig::live(anna());
    let before = rig.device.cursor();
    let dos = rig.device.frame(ServerMsg::Entries { from: before + 2, entries: vec![], head: before + 3 }, rig.now);
    assert_eq!(dos, vec![Do::Send(ClientMsg::Subscribe { since: Some(before) })]);
    assert_eq!(rig.device.cursor(), before, "nothing is skipped");
}

/// A Gebiet that came to her Gruppe and was deleted while she was away: its Lauf is still told.
#[test]
fn a_gebiet_that_came_and_went_while_she_was_away_leaves_its_lauf() {
    let mut rig = Rig::live(anna());
    rig.other(&admin(), run_start("l1", "a2"));
    rig.beat();
    rig.other(&admin(), Body::RunEnd { id: fm_domain::LaufId("l1".into()), at: None });
    rig.beat();
    rig.drop_connection();
    rig.other(&admin(), area("a2", Art::Austeilen, Some("nord"), None, square(1, 0), 1));
    rig.other(&admin(), Body::GebietRemove { id: gebiet("a2"), base_rev: 2 });
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.world().laeufe.contains_key(&fm_domain::LaufId("l1".into())));
}

/// A page asked for before a snapshot and arriving after it is not taken for the one asked for since: what came in between is in neither.
#[test]
fn a_page_from_before_it_was_asked_for_is_not_taken() {
    let mut rig = Rig::live(anna());
    let dos = rig.device.open(&blatt("a1"), rig.now);
    rig.run(dos);
    let old = rig.page(&blatt("a1")).expect("page");
    rig.other(&admin(), marks("a1", vec![mark(house(7), Status::Completed, stamp(rig.now, "adm"))]));
    rig.beat();
    let snapshot = rig.snapshot().expect("snapshot");
    let dos = rig.device.frame(ServerMsg::Resync { head: snapshot.head, floor: 0 }, rig.now);
    rig.run(dos);
    let dos = rig.device.got_snapshot(snapshot, rig.now);
    rig.run(dos);
    let dos = rig.device.got_sheet(old, rig.now);
    rig.run(dos);
    assert_eq!(rig.device.sheet(&blatt("a1")), None, "still on its way");
    rig.bring();
    assert_eq!(rig.status("a1", 7), Status::Completed);
}

/// The Gebiet came and went while she was away, and a page fetched in between reached her first.
#[test]
fn a_page_of_a_gebiet_that_came_and_went_unheard_does_not_stay() {
    let mut rig = Rig::live(anna());
    let dos = rig.device.open(&blatt("a2"), rig.now);
    rig.run(dos);
    rig.wants_sheets.clear();
    rig.drop_connection();
    let given = |group: &str, rev| area("a2", Art::Austeilen, Some(group), None, square(1, 0), rev);
    rig.other(&admin(), given("nord", 1));
    let page = rig.page(&blatt("a2")).expect("hers for a moment");
    let dos = rig.device.got_sheet(page, rig.now);
    rig.run(dos);
    rig.other(&admin(), given("sued", 2));
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.is_live() && rig.device.opened().is_empty(), "{:?}", rig.device.opened());
}
