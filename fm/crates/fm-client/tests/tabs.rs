//! The app open in two tabs: what the tab that follows does shows there at once, reaches the one that leads, and is never lost or doubled. (Every
//! order of events is the simulation's to try: `fm-sim/tests/tabs.rs`.)
mod rig;

use fm_client::{Errand, Errands, Untold};
use fm_domain::{Body, Status};
use fm_testkit::*;
use rig::{Rig, PACE};

/// A second tab of the same person, which follows the first.
fn follower(first: &Rig) -> Rig {
    let mut rig = Rig::live(anna());
    rig.device = fm_client::Device::new(rig::frame(), anna(), "tab2", Default::default(), Some(first.device.base().clone()), None, rig.now);
    rig.conn = None;
    rig.device.step_back(first.disk.0.clone(), first.disk.0.clone(), rig.now);
    rig.tick(0);
    rig.sent.clear();
    rig
}

fn left(errand: Option<Errand>) -> (u64, Untold) {
    match errand {
        Some(Errand::Leave(n, note)) => (n, *note),
        other => panic!("a note was expected: {other:?}"),
    }
}

#[test]
fn a_mark_of_the_tab_that_follows_is_sent_once_by_the_one_that_leads() {
    let mut first = Rig::live(anna());
    let mut second = follower(&first);
    let mut errands = Errands::default();
    second.mark("a1", 1, Status::Completed);
    assert_eq!(second.status("a1", 1), Status::Completed, "it shows at once");
    let (n, note) = left(errands.hand_over(&second.device, second.now));
    let dos = first.device.take(&note, first.now);
    first.run(dos);
    // the leader may have been killed after it stored the outbox and before the note was gone: taking it again changes nothing
    let dos = first.device.take(&note, first.now);
    first.run(dos);
    assert_eq!((first.status("a1", 1), first.device.waiting()), (Status::Completed, 1), "it shows in the first tab, once");
    second.device.mirror(first.disk.0.clone(), second.now);
    errands.taken(&mut second.device, n);
    assert_eq!(errands.hand_over(&second.device, second.now), None, "nothing is left to tell");
    first.tick(PACE);
    first.beat();
    second.tick(PACE);
    assert_eq!((first.commands_sent(), second.commands_sent()), (1, 0), "only the first tab sends");
    assert_eq!(first.stored("a1", 1), Some(Status::Completed));
}

#[test]
fn a_leader_that_leaves_a_note_lying_is_relieved_only_by_a_tab_the_person_sees() {
    let first = Rig::live(anna());
    let mut second = follower(&first);
    let mut errands = Errands::default();
    second.mark("a1", 1, Status::Completed);
    left(errands.hand_over(&second.device, second.now));
    let later = second.now + 1_500;
    assert_eq!(errands.tick(&second.device, true, false, later - 1), None, "it has a moment to answer");
    assert_eq!(errands.tick(&second.device, false, false, later), None, "a tab in the background leaves it alone");
    // looked at again it asks once more before it takes over
    left(errands.tick(&second.device, true, false, later));
    assert_eq!(errands.tick(&second.device, true, false, later + 1_500), Some(Errand::Relieve));
    let dos = second.device.lead(first.disk.0.clone(), second.now);
    second.run(dos);
    second.tick(PACE);
    assert_eq!((second.device.leads(), second.commands_sent()), (true, 1), "it leads and sends what it was left with");
}

/// What waits shows in both tabs; if the leader stops answering, the other one finds out without the person doing anything.
#[test]
fn a_tab_that_only_watches_asks_after_a_leader_with_something_to_send() {
    let mut first = Rig::live(anna());
    first.drop_connection();
    first.mark("a1", 1, Status::Completed);
    let second = follower(&first);
    let mut errands = Errands::default();
    let (_, note) = left(errands.tick(&second.device, true, false, second.now));
    assert!(note.is_empty(), "there is nothing to tell, only to ask");
    assert_eq!(errands.tick(&second.device, true, false, second.now + 1_500), Some(Errand::Relieve));
}

/// The names of commands: one tab hands over, and goes on counting where the other is.
#[test]
fn two_tabs_never_give_a_command_the_same_name_nor_a_mark_an_older_stamp() {
    let mut first = Rig::live(anna());
    let mut second = follower(&first);
    first.mark("a1", 1, Status::Completed);
    let (one, _) = first.device.act(Body::RunEnd { id: fm_domain::LaufId::new("l1"), at: None }, first.now);
    let (two, _) = second.device.act(Body::RunEnd { id: fm_domain::LaufId::new("l2"), at: None }, second.now);
    assert_ne!(one, two);
    // the first tab's clock went ahead; what the second marks after it saw that comes later
    first.now += 60_000;
    first.mark("a1", 1, Status::Open);
    let stamp = |rig: &Rig| rig.device.outbox().clock.clone();
    second.device.mirror(first.device.outbox().clone(), second.now);
    second.mark("a1", 1, Status::Completed);
    assert!(stamp(&second) > stamp(&first), "a later edit has the later stamp, in whichever tab it was made");
    assert_eq!(second.status("a1", 1), Status::Completed);
}

/// A note can be taken twice (the leader was killed before it was gone); a command in it still goes out once. And what is done after a note was taken
/// comes after what is in it, also when the clock was set back in between.
#[test]
fn a_note_taken_twice_counts_once_and_what_comes_after_it_is_later() {
    let mut first = Rig::live(anna());
    let mut second = follower(&first);
    second.now += 60_000;
    second.device.act(run_start("l1", "a1"), second.now);
    second.mark("a1", 1, Status::Completed);
    let (_, note) = left(Errands::default().hand_over(&second.device, second.now));
    for _ in 0..2 {
        let dos = first.device.take(&note, first.now);
        first.run(dos);
    }
    assert_eq!(first.device.waiting(), 2, "one command, one mark");
    first.mark("a1", 1, Status::Later);
    assert!(first.device.outbox().clock > second.device.outbox().clock);
}

/// The leader closes right after it sent something and before the answer: the next one asks again at once, under the same name, and it counts once.
#[test]
fn what_was_sent_and_not_answered_is_sent_again_by_the_next_leader() {
    let mut first = Rig::live(anna());
    let mut second = follower(&first);
    second.bring();
    // it led once before and sent something of its own a moment ago
    let dos = second.device.lead(first.disk.0.clone(), second.now);
    second.run(dos);
    second.mark("a1", 2, Status::Completed);
    second.tick(PACE);
    second.beat();
    second.device.step_back(second.disk.0.clone(), first.disk.0.clone(), second.now);
    first.mark("a1", 1, Status::Completed);
    first.hold = true;
    first.tick(PACE);
    second.device.mirror(first.disk.0.clone(), second.now);
    let dos = second.device.lead(first.disk.0.clone(), second.now);
    second.run(dos);
    second.tick(1);
    assert!(second.device.is_live());
    assert_eq!(
        second.sent.iter().filter(|m| matches!(m, fm_protocol::ClientMsg::Commands { commands } if commands[..] == first.device.outbox().inflight[..])).count(),
        1
    );
}

/// The browser puts the leader to sleep; another tab relieves it and sends what it had sent. When it wakes, that is not told again.
#[test]
fn a_tab_that_slept_does_not_tell_again_what_was_answered_meanwhile() {
    let mut first = Rig::live(anna());
    first.mark("a1", 1, Status::Completed);
    let mut second = follower(&first);
    let dos = second.device.lead(first.disk.0.clone(), second.now);
    second.run(dos);
    second.bring();
    second.tick(PACE);
    second.beat();
    assert_eq!(second.device.waiting(), 0, "the mark is at the server");
    first.device.step_back(first.disk.0.clone(), second.disk.0.clone(), first.now);
    assert_eq!(Errands::default().hand_over(&first.device, first.now), None);
}

/// Each tab is out with a Lauf of its own: what happens in one, asleep, awake or only looked at, moves nobody in the other, and a mark carries the Lauf
/// of the tab it was made in, whichever sends it.
#[test]
fn a_tab_stays_out_with_its_lauf_whatever_the_other_does() {
    let l1 = Some(fm_domain::LaufId::new("l1"));
    let mut first = Rig::live(anna());
    first.other(&admin(), run_start("l1", "a1"));
    first.beat();
    let dos = first.device.join(l1.clone());
    first.run(dos);
    let mut second = follower(&first);
    // the second only looked on, and is left
    second.device.join(None);
    assert_eq!(Errands::default().hand_over(&second.device, second.now), None, "that is nothing to tell");
    // it leads for a while, and gives the lead back
    let dos = second.device.lead(first.disk.0.clone(), second.now);
    second.run(dos);
    first.device.step_back(first.disk.0.clone(), second.disk.0.clone(), first.now);
    assert_eq!(second.device.outbox().lauf, None);
    assert_eq!(first.device.outbox().lauf, l1);
    first.mark("a1", 1, Status::Completed);
    let (_, note) = left(Errands::default().hand_over(&first.device, first.now));
    let dos = second.device.take(&note, second.now);
    second.run(dos);
    let marks = &second.device.outbox().marks[&blatt("a1")];
    assert!(marks[&house(1)].lauf == l1 && second.device.outbox().lauf.is_none());
}

/// The leader closes while it hands in the last edits of a person who was put out: the other tab, whose door is shut already, does it.
#[test]
fn the_last_edits_are_handed_in_by_the_tab_that_is_left() {
    let mut first = Rig::live(anna());
    let mut second = follower(&first);
    first.drop_connection();
    first.mark("a1", 1, Status::Completed);
    second.device.mirror(first.disk.0.clone(), second.now);
    second.device.frame(fm_protocol::ServerMsg::Error { code: fm_protocol::ProtocolError::Forbidden }, second.now);
    let no = fm_domain::Reason::Forbidden { why: fm_domain::Why::NoGrant };
    let dos = second.device.refused(None, &no, second.now);
    second.run(dos);
    assert!(second.device.is_shut() && second.pushes.is_empty());
    let dos = second.device.lead(first.disk.0.clone(), second.now);
    second.run(dos);
    assert_eq!(second.pushes.len(), 1);
}

/// The same when the edits come as a note: made in a tab before it heard that the person is out, taken by one whose door is shut already.
#[test]
fn a_note_that_comes_after_the_door_was_shut_is_handed_in() {
    let mut first = Rig::live(anna());
    let mut second = follower(&first);
    second.mark("a1", 1, Status::Completed);
    let (_, note) = left(Errands::default().hand_over(&second.device, second.now));
    first.device.frame(fm_protocol::ServerMsg::Error { code: fm_protocol::ProtocolError::Forbidden }, first.now);
    let no = fm_domain::Reason::Forbidden { why: fm_domain::Why::NoGrant };
    let dos = first.device.refused(None, &no, first.now);
    first.run(dos);
    assert!(first.device.is_shut() && first.pushes.is_empty());
    let dos = first.device.take(&note, first.now);
    first.run(dos);
    assert_eq!(first.pushes.len(), 1);
}

/// A leader in the background still takes every note, but the browser lets it send only once a minute: the tab the person sees takes over without waiting
/// for a note to lie. Two tabs nobody sees, or two that are both seen, leave it at that.
#[test]
fn the_tab_the_person_sees_takes_over_from_one_in_the_background() {
    let first = Rig::live(anna());
    let second = follower(&first);
    let mut errands = Errands::default();
    assert_eq!(errands.tick(&second.device, false, true, second.now), None, "not seen itself");
    assert_eq!(errands.tick(&second.device, true, false, second.now), None, "the leader is seen");
    assert_eq!(errands.tick(&second.device, true, true, second.now), Some(Errand::Relieve));
    assert_eq!(errands.tick(&second.device, true, true, second.now + 250), None, "asked once, not at every turn");
}

/// The device had no room for what was done here: this tab alone holds it, and tries again also when the person no longer sees it.
#[test]
fn what_found_no_room_is_handed_over_again_even_by_a_tab_nobody_sees() {
    let first = Rig::live(anna());
    let mut second = follower(&first);
    let mut errands = Errands::default();
    second.mark("a1", 1, Status::Completed);
    let (_, note) = left(errands.hand_over(&second.device, second.now));
    let later = second.now + 1_500;
    assert_eq!(errands.tick(&second.device, false, false, later), None, "a note that lies there is enough");
    errands.not_left();
    assert_eq!(errands.tick(&second.device, false, false, later - 1), None, "not at every beat");
    assert_eq!(left(errands.tick(&second.device, false, false, later)).1, note);
}

/// The last leader closed while it was not seen. Whoever opens the app next gets the lock from the browser and need not take it.
#[test]
fn a_tab_that_just_sat_down_waits_a_moment_for_the_lock() {
    let second = follower(&Rig::live(anna()));
    let mut errands = Errands::seated(second.now);
    assert_eq!(errands.tick(&second.device, true, true, second.now + 1_499), None);
    assert_eq!(errands.tick(&second.device, true, true, second.now + 1_500), Some(Errand::Relieve));
}

/// The leader took a note and the server said no to what is in it. The tab that left it leads next, or does something more, before it hears that the note
/// was taken: it does not ask once more (the server may have forgotten its answer and judge by the rights of now).
#[test]
fn a_note_that_is_gone_is_not_told_again_though_nobody_said_so_yet() {
    for leads_next in [true, false] {
        let mut first = Rig::live(anna());
        let mut second = follower(&first);
        let mut errands = Errands::default();
        // (nobody may give anna the Gebiet of the others)
        let (_, dos) = second.device.act(area("a3", fm_domain::Art::Austeilen, Some("sued"), None, square(0, 1), 1), second.now);
        second.run(dos);
        let (n, note) = left(errands.hand_over(&second.device, second.now));
        let dos = first.device.take(&note, first.now);
        first.run(dos);
        first.tick(PACE);
        first.beat();
        assert_eq!((first.told.len(), first.device.waiting()), (1, 0), "{:?}", first.told);

        errands.catch_up(&mut second.device, |left| left != n);
        if leads_next {
            let dos = second.device.lead(first.disk.0.clone(), second.now);
            second.run(dos);
            assert_eq!(second.device.waiting(), 0);
        } else {
            second.mark("a1", 1, Status::Completed);
            let (_, note) = left(errands.hand_over(&second.device, second.now));
            assert_eq!((note.len(), note.edits().marks.len()), (1, 1), "only what is new");
        }
        // (one that still lies there is not taken)
        errands.catch_up(&mut second.device, |_| true);
    }
}
