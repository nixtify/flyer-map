//! What a person did reaches the server in the order they did it: a command never overtakes the marks and notes made before it.
mod rig;

use fm_aktion::Fault;
use fm_client::Notice;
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

#[test]
fn what_was_not_answered_and_what_is_new_go_out_in_one_frame() {
    let mut rig = Rig::live(helper("hugo"));
    act(&mut rig, Body::Collect { gebiet: gebiet("h1") });
    beat(&mut rig);
    rig.mark("h1", 1, Status::Completed);
    // the marks are lost with the server's memory
    rig.hold = true;
    rig.tick(PACE);
    rig.held.clear();
    act(&mut rig, Body::Release { gebiet: gebiet("h1") });
    rig.tick(PACE);
    let frames = std::mem::take(&mut rig.held);
    rig.hold = false;
    // and a beat ends, unstored, after every frame
    for msg in frames {
        let outs = rig.channel.frame(&mut rig.server, rig.conn.expect("connected"), fm_protocol::ClientFrame::new(msg), rig.now);
        rig.route(outs);
        rig.server.journal_mut().fail_in = Some((1, Fault::Failed("test".into())));
        rig.beat();
    }
    beat(&mut rig);
    assert!(rig.told.is_empty(), "nothing was refused: {:?}", rig.told);
    assert_eq!((rig.stored("h1", 1), rig.device.waiting()), (Some(Status::Completed), 0));
}

/// The command is sent again with the next one, before the answer is there, and by then it would be possible.
#[test]
fn whoever_is_told_no_does_not_get_it_after_all() {
    let mut rig = Rig::live(helper("hugo"));
    rig.other(&helper("heidi"), Body::Collect { gebiet: gebiet("h1") });
    act(&mut rig, Body::Collect { gebiet: gebiet("h1") });
    rig.tick(PACE);
    rig.other(&helper("heidi"), Body::Release { gebiet: gebiet("h1") });
    act(&mut rig, Body::Collect { gebiet: gebiet("h2") });
    beat(&mut rig);
    beat(&mut rig);
    assert!(matches!(rig.told[..], [Notice::Rejected { body: Body::Collect { .. }, .. }]), "{:?}", rig.told);
    let taken = |g: &str| rig.server.world().gebiet(&gebiet(g)).and_then(|g| g.collected.as_ref()).map(|c| c.by.clone());
    assert_eq!((taken("h1"), taken("h2")), (None, Some("hugo".into())));
}

#[test]
fn a_clean_up_that_was_refused_removes_nothing_later() {
    let mut rig = Rig::live(lead());
    rig.open("a1");
    let done = |n: usize, at: u64| marks("a1", vec![mark(house(n), Status::Completed, stamp(at, "x"))]);
    let (expect, now) = (Counts { marks: 1, notes: 0 }, rig.now);
    rig.other(&admin(), done(1, now));
    rig.beat();
    // two are there by now, not the one the person agreed to
    rig.other(&admin(), done(2, now + 1));
    act(&mut rig, Body::Cleanup { gebiet: gebiet("a1"), keys: Some(vec![house(1), house(2)]), expect });
    rig.tick(PACE);
    // and then one again
    rig.other(&admin(), Body::Cleanup { gebiet: gebiet("a1"), keys: Some(vec![house(2)]), expect });
    act(&mut rig, run_start("l1", "a1"));
    beat(&mut rig);
    beat(&mut rig);
    assert!(matches!(rig.told[..], [Notice::Rejected { body: Body::Cleanup { .. }, .. }]), "{:?}", rig.told);
    assert_eq!(rig.stored("a1", 1), Some(Status::Completed));
}

/// Heidi took the Gebiet in a beat that was never stored: nobody has it, and Hugo must not be told that she does.
#[test]
fn a_no_that_rests_on_a_lost_beat_is_not_told() {
    let mut rig = Rig::live(helper("hugo"));
    rig.other(&helper("heidi"), Body::Collect { gebiet: gebiet("h1") });
    act(&mut rig, Body::Collect { gebiet: gebiet("h1") });
    rig.tick(PACE);
    rig.server.journal_mut().fail_in = Some((1, Fault::Failed("test".into())));
    rig.beat();
    beat(&mut rig);
    assert!(rig.told.is_empty(), "nothing was refused: {:?}", rig.told);
    let by = rig.server.world().gebiet(&gebiet("h1")).and_then(|g| g.collected.as_ref()).map(|c| c.by.clone());
    assert_eq!(by, Some("hugo".into()));
}
