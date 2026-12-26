//! The person is done in a Gebiet and leaves it before the server has what they marked: how far it is stays as they saw it.
mod rig;

use fm_domain::{Body, LaufId, Status};
use fm_protocol::ServerMsg;
use fm_testkit::*;
use rig::{Rig, PACE};

fn done(rig: &Rig) -> Option<u32> {
    rig.device.known_tally(&blatt("a1")).map(|t| t.houses[Status::Completed.index()])
}

fn leave(rig: &mut Rig) {
    let dos = rig.device.close(&blatt("a1"));
    rig.run(dos);
}

fn worked() -> Rig {
    let mut rig = Rig::live(admin());
    rig.open("a1");
    rig.bring();
    rig.mark("a1", 1, Status::Completed);
    rig.mark("a1", 2, Status::Completed);
    rig
}

#[test]
fn the_progress_does_not_fall_back_when_one_is_done() {
    let mut rig = worked();
    leave(&mut rig);
    assert_eq!(done(&rig), Some(2), "right away");
    for _ in 0..3 {
        rig.tick(PACE);
        assert_eq!(done(&rig), Some(2), "on its way");
        rig.beat();
        assert_eq!(done(&rig), Some(2), "and when the server has it");
    }
    assert!(rig.device.opened().is_empty(), "then the sheet goes");
}

#[test]
fn nor_without_a_network() {
    let mut rig = worked();
    rig.drop_connection();
    leave(&mut rig);
    rig.now += 10 * PACE;
    assert_eq!((done(&rig), rig.device.waiting()), (Some(2), 2));
}

#[test]
fn nothing_waits_nothing_is_kept() {
    let mut rig = worked();
    rig.tick(PACE);
    rig.beat();
    rig.tick(PACE);
    leave(&mut rig);
    assert!(rig.device.opened().is_empty() && done(&rig) == Some(2));
}

#[test]
fn whoever_comes_back_meanwhile_keeps_it() {
    let mut rig = worked();
    leave(&mut rig);
    rig.open("a1");
    for _ in 0..3 {
        rig.tick(PACE);
        rig.beat();
    }
    assert!(rig.device.holds_sheet(&blatt("a1")) && rig.status("a1", 1) == Status::Completed);
}

#[test]
fn an_app_killed_meanwhile_still_lets_it_go() {
    let mut rig = worked();
    rig.drop_connection();
    leave(&mut rig);
    rig.restart();
    assert_eq!(done(&rig), Some(2), "as it was seen");
    for _ in 0..3 {
        rig.tick(PACE);
        rig.beat();
    }
    assert_eq!((done(&rig), rig.device.waiting()), (Some(2), 0));
    assert!(rig.device.opened().is_empty(), "nobody asked for it since");
}

#[test]
fn nor_while_the_sheet_is_fetched_anew() {
    let mut rig = worked();
    let dos = rig.device.frame(ServerMsg::Resync { head: 0, floor: 0 }, rig.now);
    rig.run(dos);
    let snapshot = rig.snapshot().expect("readable");
    let dos = rig.device.got_snapshot(snapshot, rig.now);
    rig.run(dos);
    assert!(rig.wants_sheets.contains(&blatt("a1")));
    leave(&mut rig);
    rig.bring();
    assert_eq!(done(&rig), Some(2), "as soon as it is here");
    for _ in 0..3 {
        rig.tick(PACE);
        rig.beat();
    }
    assert!(done(&rig) == Some(2) && rig.device.opened().is_empty());
}

/// A guest marks and is done, and the Lauf ends before the server has it. `first`: they were done before the news of it, or are put out of the Gebiet by it.
fn shut_out(first: bool, heard: bool) -> Rig {
    let mut rig = Rig::new(guest("gast", &["l1"]));
    rig.other(&anna(), run_start("l1", "a1"));
    rig.beat();
    rig.tick(0);
    rig.bring();
    rig.open("a1");
    rig.bring();
    rig.drop_connection();
    rig.mark("a1", 1, Status::Completed);
    if first {
        leave(&mut rig);
    }
    rig.other(&anna(), Body::RunEnd { id: LaufId::new("l1"), at: None });
    rig.beat();
    rig.tick(10 * PACE);
    rig.bring();
    if !first {
        leave(&mut rig);
    }
    if heard {
        rig.push();
    } else {
        let dos = rig.device.handed_in(None, rig.now);
        rig.run(dos);
    }
    assert!(rig.device.is_shut());
    rig
}

#[test]
fn nothing_is_kept_by_whom_the_door_is_shut_on() {
    for (first, heard) in [(true, true), (true, false), (false, true), (false, false)] {
        let rig = shut_out(first, heard);
        let disk = rig.disk.1.as_ref().expect("stored");
        assert!(rig.device.opened().is_empty() && disk.sheets.is_empty() && disk.leaving.is_empty(), "done before it: {first}, handed in: {heard}");
        assert_eq!(rig.device.waiting(), usize::from(!heard), "what nobody heard of stays in the outbox");
    }
}
