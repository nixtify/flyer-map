//! One stroke over many houses is one step: stored once, and all of it or nothing.
mod rig;

use fm_client::Do;
use fm_domain::{Key, Reason, Status};
use fm_testkit::*;
use rig::{Rig, PACE};

#[test]
fn many_keys_are_stored_once_and_reach_the_server_together() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    let keys: Vec<Key> = (0..462).map(house).collect();
    let dos = rig.device.mark(&blatt("a1"), &keys, Status::Completed, rig.now).expect("may mark");
    assert!(matches!(&dos[..], [Do::SaveOutbox]), "the outbox is written whole: once for the stroke, not once for each house");
    assert_eq!(rig.device.outbox().marks[&blatt("a1")].len(), 462);
    rig.run(dos);
    rig.tick(PACE);
    rig.beat();
    assert_eq!((rig.stored("a1", 0), rig.stored("a1", 461), rig.device.waiting()), (Some(Status::Completed), Some(Status::Completed), 0));
}

#[test]
fn a_stroke_with_a_key_that_cannot_be_sent_sets_nothing() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    let refused = rig.device.mark(&blatt("a1"), &[house(1), Key::house("ü ")], Status::Completed, rig.now);
    assert_eq!((refused, rig.status("a1", 1), rig.device.waiting()), (Err(Reason::BadKey), Status::Open, 0));
}
