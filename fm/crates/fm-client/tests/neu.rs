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
    beat(&mut rig);
    assert!(!rig.device.opened().contains(&blatt("neu")) && rig.device.sheet(&blatt("neu")).is_none());
}
