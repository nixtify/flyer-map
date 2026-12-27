//! A Gebiet without the network whose marks this device let go: what it says of the houses, and what it must not say to the server.
mod rig;

use fm_domain::Status;
use fm_testkit::*;
use rig::{Rig, PACE};

/// House 1 of `h1` is done and stored, the device let the sheet go, and the app starts again without the network.
fn back_without_its_marks() -> Rig {
    let mut rig = Rig::live(admin());
    rig.open("h1");
    rig.mark("h1", 1, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    let dos = rig.device.close(&blatt("h1"));
    rig.run(dos);
    rig.restart();
    rig.device.open(&blatt("h1"), rig.now);
    rig
}

#[test]
fn without_the_sheet_nothing_is_known_of_a_house_but_what_was_marked_here() {
    let mut rig = back_without_its_marks();
    let known = |rig: &Rig, n: usize| rig.device.known_status(&blatt("h1"), &house(n));
    assert_eq!((rig.stored("h1", 1), known(&rig, 1)), (Some(Status::Completed), None), "the server knows better than \"open\"");
    rig.mark("h1", 2, Status::Later);
    assert_eq!((known(&rig, 1), known(&rig, 2)), (None, Some(Status::Later)));
}

#[test]
fn with_the_sheet_a_house_nobody_marked_is_open() {
    let mut rig = Rig::live(admin());
    rig.open("h1");
    assert_eq!(rig.device.known_status(&blatt("h1"), &house(1)), Some(Status::Open));
}

/// Why nobody may write a status that was only guessed: the later word counts, whatever the device knew.
#[test]
fn what_is_marked_without_the_sheet_counts_over_what_was_there() {
    let mut rig = back_without_its_marks();
    rig.mark("h1", 1, Status::Open);
    for _ in 0..4 {
        rig.tick(PACE);
        rig.bring();
        rig.beat();
    }
    assert_eq!((rig.device.waiting(), rig.stored("h1", 1)), (0, Some(Status::Open)));
}
