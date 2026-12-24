//! What a person did reaches the server in the order they did it: a command never overtakes the marks and notes made before it.
mod rig;

use fm_domain::{note::Flag, Action, Body, Counts, LaufId, LaufStatus, Status};
use fm_testkit::*;
use rig::{Rig, PACE};

fn act(rig: &mut Rig, body: Body) {
    let dos = rig.device.act(body, rig.now).1;
    rig.run(dos);
}

/// One beat goes out and is stored.
fn beat(rig: &mut Rig) {
    rig.tick(PACE);
    rig.beat();
}

#[test]
fn a_helper_who_gives_a_gebiet_back_loses_nothing_they_did_in_it() {
    let mut rig = Rig::live(helper("hugo"));
    // all of it without a network, or simply within one beat
    act(&mut rig, Body::Collect { gebiet: gebiet("h1") });
    rig.mark("h1", 1, Status::Completed);
    rig.mark("h1", 2, Status::Later);
    let (_, dos) = rig.device.note(None, &blatt("h1"), &house(1), Some(Flag::Info), "Kiste im Hof", None, false, rig.now).expect("may annotate");
    rig.run(dos);
    act(&mut rig, Body::Release { gebiet: gebiet("h1") });
    assert!(!rig.device.may_in(Action::Mark, &blatt("h1"), rig.now), "given back: nothing more is marked there");
    assert_eq!(rig.status("h1", 1), Status::Completed, "what waits is still shown");
    rig.restart();
    assert_eq!(rig.status("h1", 1), Status::Completed, "also after the app was killed");
    rig.tick(0);
    rig.bring();
    beat(&mut rig);
    assert!(rig.told.is_empty(), "nothing was refused: {:?}", rig.told);
    assert_eq!((rig.stored("h1", 1), rig.stored("h1", 2), rig.device.waiting()), (Some(Status::Completed), Some(Status::Later), 0));
    let page = rig.page(&blatt("h1")).expect("a Helper reads it");
    let mut sheet = fm_domain::Sheet::default();
    assert!(page.lay_over(&mut sheet) && sheet.notes.len() == 1, "and the note is there");
}

#[test]
fn a_clean_up_counts_the_marks_made_just_before_it() {
    let mut rig = Rig::live(lead());
    rig.open("a1");
    rig.mark("a1", 1, Status::Completed);
    let expect = Counts { marks: 1, notes: 0 };
    act(&mut rig, Body::Cleanup { gebiet: gebiet("a1"), keys: Some(vec![house(1)]), expect });
    beat(&mut rig);
    assert!(rig.told.is_empty(), "what the person agreed to is what is there: {:?}", rig.told);
    assert_eq!((rig.status("a1", 1), rig.device.waiting()), (Status::Open, 0));
}

#[test]
fn a_lauf_begun_and_ended_without_a_network_keeps_the_houses_done_in_it() {
    let mut rig = Rig::live(anna());
    act(&mut rig, run_start("l1", "a1"));
    let dos = rig.device.join(Some(LaufId::new("l1")));
    rig.run(dos);
    rig.mark("a1", 1, Status::Completed);
    rig.mark("a1", 2, Status::Completed);
    rig.now += 1_000;
    act(&mut rig, Body::RunEnd { id: LaufId::new("l1"), at: None });
    beat(&mut rig);
    assert!(rig.told.is_empty(), "nothing was refused: {:?}", rig.told);
    let lauf = &rig.server.world().laeufe[&LaufId::new("l1")];
    assert_eq!((lauf.status, lauf.houses), (LaufStatus::Ended, 2));
}

#[test]
fn when_the_server_loses_a_beat_what_comes_after_does_not_overtake_it() {
    let mut rig = Rig::live(helper("hugo"));
    act(&mut rig, Body::Collect { gebiet: gebiet("h1") });
    // the beat is on its way, and the server ends before it is stored; the connection stays, and nobody hears of it
    rig.hold = true;
    rig.tick(PACE);
    (rig.hold, rig.held) = (false, vec![]);
    rig.mark("h1", 1, Status::Completed);
    beat(&mut rig);
    assert!(rig.told.is_empty(), "nothing was refused: {:?}", rig.told);
    assert_eq!((rig.stored("h1", 1), rig.device.waiting()), (Some(Status::Completed), 0));
}
