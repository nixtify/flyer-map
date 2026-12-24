//! Being out with a Lauf on a device: the others are told, and what is marked is made in it, with a network or without.
mod rig;

use fm_domain::{Body, Status};
use fm_testkit::*;
use rig::{Rig, PACE};

/// "Mitmachen" (FEATURES.md N5): the device says which Lauf the person is out with, and the others see it; after the connection dropped it is
/// said again by itself; once the Lauf has ended nobody is in it.
#[test]
fn the_lauf_one_is_out_with_is_told_and_told_again_after_a_reconnect() {
    let mut rig = Rig::live(anna());
    rig.other(&admin(), run_start("l1", "a1"));
    rig.beat();
    let l1 = fm_domain::LaufId::new("l1");
    let in_it = |rig: &Rig| rig.device.online().iter().any(|o| o.principal == "anna" && o.lauf.as_ref() == Some(&l1));
    let dos = rig.device.join(Some(l1.clone()));
    rig.run(dos);
    rig.beat();
    assert!(in_it(&rig) && rig.device.lauf() == Some(&l1), "the others are told (she hears it too)");
    rig.drop_connection();
    rig.tick(60_000);
    rig.bring();
    rig.beat();
    assert!(rig.device.is_live() && in_it(&rig), "after a reconnect it is said again");
    rig.other(&admin(), Body::RunEnd { id: l1.clone(), at: None });
    rig.beat();
    assert!(!in_it(&rig) && rig.device.lauf().is_none(), "an ended Lauf has nobody in it");
}

/// Starting a Lauf and joining it at once: the device says so before the server knows the Lauf (the start is still on its way), and says it
/// again when the Lauf comes back confirmed.
#[test]
fn joining_a_lauf_just_started_on_this_device_counts_once_the_server_has_it() {
    let mut rig = Rig::live(lead());
    let l1 = fm_domain::LaufId::new("l1");
    let (_, dos) = rig.device.act(run_start("l1", "a1"), rig.now);
    rig.run(dos);
    let dos = rig.device.join(Some(l1.clone()));
    rig.run(dos);
    rig.beat();
    rig.tick(PACE);
    rig.beat();
    rig.beat();
    assert!(rig.device.world().laeufe.contains_key(&l1), "the Lauf is stored");
    assert!(rig.device.online().iter().any(|o| o.principal == "lea" && o.lauf.as_ref() == Some(&l1)), "and she is in it: {:?}", rig.device.online());
}

/// What the server would refuse the device does not show as done.
#[test]
fn nothing_is_marked_in_a_task_at_rest() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    let rahmen = fm_domain::RahmenIn { verteilen: fm_domain::Stand::Abgeschlossen, ..fm_domain::RahmenIn::of(&Default::default()) };
    rig.other(&admin(), Body::Rahmen { rahmen });
    rig.beat();
    assert_eq!(rig.device.mark(&blatt("a1"), &[house(1)], Status::Completed, rig.now), Err(fm_domain::Reason::AufgabeRuht));
}

/// A phone without a network, and the app is closed in between: the Lauf began and paused when the person said so, and the marks are its own.
#[test]
fn a_lauf_begun_offline_keeps_its_times_and_its_marks() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.drop_connection();
    let began = rig.now;
    let l1 = fm_domain::LaufId("l1".into());
    let act = |rig: &mut Rig, body: Body| {
        let (_, dos) = rig.device.act(body, rig.now);
        rig.run(dos);
    };
    act(&mut rig, run_start("l1", "a1"));
    let dos = rig.device.join(Some(l1.clone()));
    rig.run(dos);
    rig.now += 600_000;
    act(&mut rig, Body::RunUpdate { id: l1.clone(), persons: None, join: None, paused: Some(true), at: None });
    rig.now += 600_000;
    rig.restart();
    rig.mark("a1", 1, Status::Completed);
    let marked = rig.now;
    for _ in 0..4 {
        rig.tick(PACE);
        rig.beat();
        rig.bring();
    }
    let lauf = rig.server.world().laeufe[&l1].clone();
    let times: Vec<(u64, bool)> = lauf.changes().iter().map(|c| (c.at, c.paused)).collect();
    assert_eq!(times, [(began, false), (began + 600_000, true)]);
    assert_eq!((lauf.houses, lauf.time(marked).ran), (1, 600_000), "marked after the restart, in the same Lauf");
    assert_eq!(rig.device.sheet(&blatt("a1")).expect("held").marks[&house(1)].lauf, Some(l1));
}
