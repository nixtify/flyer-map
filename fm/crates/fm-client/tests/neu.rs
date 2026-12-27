//! A Gebiet that was drawn on this device a moment ago, and is worked in before the server knows it.
mod rig;

use fm_domain::{Art, Body, Status};
use fm_testkit::*;
use rig::{Rig, PACE};

fn draw(rig: &mut Rig, name: &str) {
    let dos = rig.device.act(area(name, Art::Austeilen, None, None, square(5, 5), 0), rig.now).1;
    rig.run(dos);
}

/// One beat goes out and is stored, and what the device asked for comes.
fn beat(rig: &mut Rig) {
    rig.tick(PACE);
    rig.beat();
    rig.bring();
}

#[test]
fn what_is_marked_in_a_gebiet_just_drawn_stays_to_be_seen() {
    let mut rig = Rig::live(admin());
    draw(&mut rig, "neu");
    // the browser asks at once, long before the beat
    rig.open("neu");
    rig.mark("neu", 1, Status::Completed);
    assert!(rig.device.sheet(&blatt("neu")).is_some_and(|s| s.tally().houses.iter().sum::<u32>() == 1), "also counted before the server knows it");
    beat(&mut rig);
    assert_eq!((rig.stored("neu", 1), rig.device.waiting()), (Some(Status::Completed), 0));
    assert_eq!(rig.status("neu", 1), Status::Completed);
    rig.mark("neu", 2, Status::Later);
    beat(&mut rig);
    rig.other(&lead(), Body::Gruppe { gruppe: fm_domain::GruppeIn { id: gruppe("x"), name: "X".into(), color: 0, size: None, schalter: None, base_rev: 0 } });
    beat(&mut rig);
    assert_eq!((rig.status("neu", 1), rig.status("neu", 2)), (Status::Completed, Status::Later));
}

#[test]
fn it_is_seen_without_a_gap_and_costs_no_fetch() {
    let mut rig = Rig::live(admin());
    draw(&mut rig, "neu");
    let dos = rig.device.open(&blatt("neu"), rig.now);
    rig.run(dos);
    rig.mark("neu", 1, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    assert_eq!((rig.device.waiting(), rig.status("neu", 1)), (0, Status::Completed), "in the very moment it is confirmed");
    assert!(!rig.wants_snapshot && rig.wants_sheets.is_empty(), "nothing is asked for: whoever saw it begin has all there is");
}

#[test]
fn it_is_held_also_when_a_snapshot_comes_before_the_beat() {
    let mut rig = Rig::live(admin());
    draw(&mut rig, "neu");
    rig.open("neu");
    rig.mark("neu", 1, Status::Completed);
    let dos = rig.device.frame(fm_protocol::ServerMsg::Resync { head: 1, floor: 1 }, rig.now);
    rig.run(dos);
    rig.bring();
    assert_eq!(rig.device.waiting(), 2, "the snapshot knew nothing of it");
    beat(&mut rig);
    assert_eq!((rig.stored("neu", 1), rig.device.waiting(), rig.status("neu", 1)), (Some(Status::Completed), 0, Status::Completed));
}

/// The snapshot was cut before the Gebiet was there and comes after the news of it.
#[test]
fn a_snapshot_from_before_it_does_not_take_it_away() {
    let mut rig = Rig::live(admin());
    let before = rig.snapshot().expect("a snapshot");
    draw(&mut rig, "neu");
    rig.open("neu");
    rig.mark("neu", 1, Status::Completed);
    beat(&mut rig);
    let dos = rig.device.frame(fm_protocol::ServerMsg::Resync { head: 1, floor: 1 }, rig.now);
    rig.run(dos);
    rig.wants_snapshot = false;
    let dos = rig.device.got_snapshot(before, rig.now);
    rig.run(dos);
    for _ in 0..3 {
        beat(&mut rig);
    }
    assert_eq!((rig.stored("neu", 1), rig.status("neu", 1)), (Some(Status::Completed), Status::Completed));
}

#[test]
fn drawn_and_marked_without_a_network_it_is_there_after_a_restart() {
    let mut rig = Rig::live(admin());
    rig.drop_connection();
    draw(&mut rig, "neu");
    rig.open("neu");
    rig.mark("neu", 1, Status::Completed);
    rig.restart();
    rig.open("neu");
    assert_eq!(rig.status("neu", 1), Status::Completed);
    for _ in 0..4 {
        beat(&mut rig);
    }
    assert_eq!((rig.stored("neu", 1), rig.device.waiting(), rig.status("neu", 1)), (Some(Status::Completed), 0, Status::Completed));
}

/// Changed before the device hears of it: it may have been somebody else's for a while, so the sheet is fetched.
#[test]
fn one_that_was_changed_right_away_is_fetched() {
    let mut rig = Rig::live(admin());
    draw(&mut rig, "neu");
    rig.open("neu");
    rig.mark("neu", 1, Status::Completed);
    rig.tick(PACE);
    rig.other(&admin(), area("neu", Art::Austeilen, Some("nord"), None, square(5, 5), 1));
    rig.beat();
    rig.bring();
    assert_eq!((rig.device.waiting(), rig.status("neu", 1)), (0, Status::Completed));
    assert!(rig.device.sheet(&blatt("neu")).is_some());
}

#[test]
fn one_the_server_does_not_take_is_not_open_any_more() {
    let mut rig = Rig::live(admin());
    // somebody draws one in the same place first
    rig.other(&admin(), area("eher", Art::Austeilen, None, None, square(5, 5), 0));
    draw(&mut rig, "neu");
    rig.open("neu");
    beat(&mut rig);
    assert_eq!(rig.told.len(), 1, "{:?}", rig.told);
    assert!(!rig.device.opened().contains(&blatt("neu")) && rig.device.sheet(&blatt("neu")).is_none());
}

/// Asked for, and out of sight in the snapshot: the device lets go of it instead of asking on and on until it may be seen for a moment.
#[test]
fn what_a_snapshot_says_is_out_of_sight_is_not_asked_for_any_more() {
    let mut rig = Rig::live(anna());
    let h = |rev| area("h", Art::Abholen, None, None, square(0, 2), rev);
    rig.other(&admin(), collected_by(h(1), "nord"));
    rig.beat();
    rig.bring();
    let dos = rig.device.open(&blatt("h"), rig.now);
    rig.run(dos);
    assert_eq!(std::mem::take(&mut rig.wants_sheets), [blatt("h")]);
    rig.other(&admin(), h(2));
    rig.beat();
    while std::mem::take(&mut rig.wants_snapshot) {
        let snapshot = rig.snapshot().expect("a snapshot");
        let dos = rig.device.got_snapshot(snapshot, rig.now);
        rig.run(dos);
    }
    assert!(rig.device.world().gebiet(&gebiet("h")).is_none());
    rig.tick(1_000);
    assert!(rig.wants_sheets.is_empty() && !rig.device.opened().contains(&blatt("h")), "{:?}", rig.wants_sheets);
}

/// Its number was used before, by a Gebiet deleted long ago: the server says no, nothing else happens, and the device asks at once what became of it.
#[test]
fn one_with_a_used_number_is_settled_with_the_answer() {
    let mut rig = Rig::live(admin());
    rig.drop_connection();
    rig.other(&admin(), area("neu", Art::Austeilen, None, None, square(5, 5), 0));
    rig.other(&admin(), Body::GebietRemove { id: gebiet("neu"), base_rev: 1 });
    rig.beat();
    rig.disk.1 = None;
    rig.restart();
    rig.tick(60_000);
    rig.bring();
    draw(&mut rig, "neu");
    let dos = rig.device.open(&blatt("neu"), rig.now);
    rig.run(dos);
    rig.tick(PACE);
    rig.beat();
    assert_eq!((rig.told.len(), rig.wants_sheets.as_slice()), (1, [blatt("neu")].as_slice()), "{:?}", rig.told);
}

/// The snapshot takes longer than a beat and somebody does something in every one: it is taken all the same, and what waits here is sent.
#[test]
fn a_slow_snapshot_does_not_keep_a_busy_device_from_sending() {
    let mut rig = Rig::live(admin());
    rig.mark("a1", 1, Status::Completed);
    let dos = rig.device.frame(fm_protocol::ServerMsg::Resync { head: 1, floor: 1 }, rig.now);
    rig.run(dos);
    let slow = rig.snapshot().expect("a snapshot");
    rig.wants_snapshot = false;
    for n in 2..4 {
        rig.other(&lead(), marks("a1", vec![mark(house(n), Status::Later, stamp(rig.now, "x"))]));
        rig.tick(PACE);
        rig.beat();
    }
    let dos = rig.device.got_snapshot(slow, rig.now);
    rig.run(dos);
    assert!(rig.device.is_live() && !rig.wants_snapshot);
    rig.tick(PACE);
    rig.beat();
    assert_eq!((rig.stored("a1", 1), rig.device.waiting()), (Some(Status::Completed), 0));
}

/// Drawn by somebody else and opened while an older snapshot is still on its way: the snapshot knows nothing of it, and the question stands.
#[test]
fn one_opened_while_an_older_snapshot_was_on_its_way_stays_open() {
    let mut rig = Rig::live(admin());
    let dos = rig.device.frame(fm_protocol::ServerMsg::Resync { head: 1, floor: 1 }, rig.now);
    rig.run(dos);
    let slow = rig.snapshot().expect("a snapshot");
    rig.wants_snapshot = false;
    rig.other(&admin(), area("spaet", Art::Austeilen, None, None, square(5, 5), 0));
    rig.beat();
    let dos = rig.device.open(&blatt("spaet"), rig.now);
    rig.run(dos);
    let dos = rig.device.got_snapshot(slow, rig.now);
    rig.run(dos);
    rig.bring();
    rig.mark("spaet", 1, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    rig.bring();
    assert_eq!((rig.stored("spaet", 1), rig.status("spaet", 1)), (Some(Status::Completed), Status::Completed));
}

/// The server did not take it, the device asks what became of it, and meanwhile the person draws it again: it waits for the new one to begin.
#[test]
fn one_drawn_again_while_it_was_asked_for_stays_open() {
    let mut rig = Rig::live(admin());
    let dos = rig.device.open(&blatt("neu"), rig.now);
    rig.run(dos);
    rig.wants_sheets.clear();
    draw(&mut rig, "neu");
    let dos = rig.device.frame(fm_protocol::ServerMsg::Resync { head: 1, floor: 1 }, rig.now);
    rig.run(dos);
    rig.bring_once();
    rig.tick(PACE);
    rig.beat();
    rig.bring();
    rig.mark("neu", 1, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    assert_eq!((rig.stored("neu", 1), rig.status("neu", 1)), (Some(Status::Completed), Status::Completed));
}

/// Somebody else draws one: whoever hears of it from its first moment has all there is, and nobody fetches everything anew for it.
#[test]
fn one_that_somebody_else_draws_costs_nobody_a_snapshot() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.other(&admin(), area("neu", Art::Austeilen, Some("nord"), None, square(5, 5), 0));
    rig.beat();
    assert!(!rig.wants_snapshot && rig.wants_sheets.is_empty() && rig.device.is_live());
    rig.open("neu");
    rig.mark("neu", 1, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    assert_eq!((rig.stored("neu", 1), rig.status("neu", 1)), (Some(Status::Completed), Status::Completed));
    // nor later, when the rights of others change (one that is none of her business goes to another Gruppe), or when it is deleted
    let elsewhere = |rig: &mut Rig, gruppe: Option<&str>, rev| {
        rig.other(&admin(), area("a2", Art::Austeilen, gruppe, None, square(1, 0), rev));
        rig.beat();
    };
    elsewhere(&mut rig, None, 1);
    assert!(!rig.wants_snapshot && rig.device.is_live(), "drawn");
    rig.other(&admin(), Body::GebietRemove { id: gebiet("neu"), base_rev: 1 });
    rig.beat();
    elsewhere(&mut rig, Some("sued"), 2);
    assert!(!rig.wants_snapshot && rig.device.is_live(), "deleted");
}

/// The server was set back to an earlier state: the device takes it over once, and does not ask on and on.
#[test]
fn a_server_that_was_set_back_is_believed() {
    let mut rig = Rig::live(admin());
    for n in 1..4 {
        rig.other(&lead(), marks("a1", vec![mark(house(n), Status::Later, stamp(rig.now, "x"))]));
    }
    rig.beat();
    rig.drop_connection();
    let earlier = Rig::new(admin());
    (rig.server, rig.channel) = (earlier.server, earlier.channel);
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.is_live() && !rig.wants_snapshot);
    rig.other(&admin(), area("danach", Art::Austeilen, None, None, square(5, 5), 0));
    rig.tick(PACE);
    rig.beat();
    assert!(rig.device.world().gebiet(&gebiet("danach")).is_some());
}
