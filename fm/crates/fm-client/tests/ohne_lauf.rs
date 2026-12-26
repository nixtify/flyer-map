//! What is distributed is marked in a Lauf; the device knows it before it asks, also without a network.
mod rig;

use fm_client::{Config, Device};
use fm_domain::{Body, GruppeIn, Join, LaufId, LaufIn, LaufStatus, Reason, Status};
use fm_rights::Capability;
use fm_testkit::*;
use rig::{Rig, PACE};

fn run(id: &str, g: &str, sonder: bool) -> Body {
    Body::RunStart { run: LaufIn { id: LaufId::new(id), blatt: blatt(g), persons: 1, join: Join::Team, sonder, at: None } }
}
fn try_mark(rig: &mut Rig, g: &str, n: usize) -> Result<(), Reason> {
    rig.device.mark(&blatt(g), &[house(n)], Status::Completed, rig.now).map(|dos| rig.run(dos))
}
fn marks_in(rig: &Rig, g: &str) -> bool {
    rig.device.marks_in(&blatt(g), rig.now)
}

#[test]
fn distributing_takes_a_lauf_of_this_gebiet_and_collecting_takes_none() {
    let mut rig = Rig::live(admin());
    for g in ["a1", "a2", "a1!e"] {
        rig.open(g);
    }
    assert_eq!((marks_in(&rig, "a1"), try_mark(&mut rig, "a1", 1)), (false, Err(Reason::OhneLauf)));
    assert_eq!((rig.device.waiting(), rig.status("a1", 1)), (0, Status::Open), "nothing is shown that will not hold");
    assert_eq!((marks_in(&rig, "a1!e"), try_mark(&mut rig, "a1!e", 1)), (true, Ok(())));
    let dos = rig.device.join(Some(LaufId::new("da-a1")), rig.now);
    rig.run(dos);
    assert_eq!((marks_in(&rig, "a1"), try_mark(&mut rig, "a1", 1)), (true, Ok(())));
    assert_eq!((marks_in(&rig, "a2"), try_mark(&mut rig, "a2", 1)), (false, Err(Reason::OhneLauf)), "out next door is not out here");
    // it ends elsewhere: the device says no from then on
    rig.other(&admin(), Body::RunEnd { id: LaufId::new("da-a1"), at: None });
    rig.beat();
    assert_eq!((marks_in(&rig, "a1"), try_mark(&mut rig, "a1", 2)), (false, Err(Reason::OhneLauf)));
}

/// Two phones of one Gruppe without a network both begin in the same Gebiet, and one of them is told of the end of its Lauf too late: nothing is lost.
#[test]
fn what_was_marked_without_a_network_arrives_with_its_lauf() {
    let mut rig = Rig::live(lead());
    rig.open("a1");
    rig.drop_connection();
    rig.other(&anna(), run("hers", "a1", false));
    for (g, id, sonder, n) in [("a1", "mine", false, 1), ("a1", "right", true, 2)] {
        let (_, dos) = rig.device.act(run(id, g, sonder), rig.now);
        rig.run(dos);
        let dos = rig.device.join(Some(LaufId::new(id)), rig.now);
        rig.run(dos);
        try_mark(&mut rig, g, n).expect("in what was just begun");
        if sonder {
            let (_, dos) = rig.device.act(Body::RunEnd { id: LaufId::new(id), at: None }, rig.now);
            rig.run(dos);
        }
    }
    for _ in 0..8 {
        rig.tick(PACE);
        rig.beat();
        rig.bring();
    }
    assert_eq!((rig.stored("a1", 1), rig.stored("a1", 2), rig.device.waiting()), (Some(Status::Completed), Some(Status::Completed), 0));
    let world = rig.server.world();
    let it = |id: &str| world.laeufe.get(&LaufId::new(id)).map(|l| (l.sonder, l.houses, l.status)).unwrap();
    assert_eq!(it("mine"), (false, 1, LaufStatus::Active));
    assert_eq!(it("right"), (true, 1, LaufStatus::Ended));
    assert_eq!(it("hers"), (false, 0, LaufStatus::Active), "and the one of the others goes on beside it");
}

/// Without a network the device knows itself that its Sonderänderung changed something, before the server has counted it.
#[test]
fn what_is_still_to_be_brought_is_known() {
    let mut rig = Rig::live(lead());
    rig.open("a1");
    let s1 = LaufId::new("s1");
    let (_, dos) = rig.device.act(run("s1", "a1", true), rig.now);
    rig.run(dos);
    let dos = rig.device.join(Some(s1.clone()), rig.now);
    rig.run(dos);
    assert!(!rig.device.brings_to(&s1));
    try_mark(&mut rig, "a1", 1).expect("in it");
    let dos = rig.device.join(None, rig.now);
    rig.run(dos);
    let said = |rig: &Rig| (rig.device.brings_to(&s1), rig.device.world().laeufe[&s1].changed_nothing());
    assert_eq!(said(&rig), (true, true));
    rig.tick(PACE);
    rig.beat();
    assert_eq!(said(&rig), (false, false));
}

/// Whoever turns to something else is done putting right: with "Fertig", with another Lauf and with another Sonderänderung alike.
#[test]
fn a_sonderaenderung_ends_when_its_person_turns_to_something_else() {
    let mut rig = Rig::live(lead());
    let begin = |rig: &mut Rig, id: &str, sonder| {
        let (_, dos) = rig.device.act(run(id, "a1", sonder), rig.now);
        rig.run(dos);
        let dos = rig.device.join(Some(LaufId::new(id)), rig.now);
        rig.run(dos);
    };
    for (id, sonder) in [("s1", true), ("s2", true), ("l1", false), ("s3", true)] {
        begin(&mut rig, id, sonder);
    }
    let dos = rig.device.join(None, rig.now);
    rig.run(dos);
    let ended = |rig: &Rig, id: &str| rig.device.world().laeufe[&LaufId::new(id)].status == LaufStatus::Ended;
    assert_eq!(["s1", "s2", "l1", "s3"].map(|id| ended(&rig, id)), [true, true, false, true], "shown at once; a Lauf goes on without them");
    rig.tick(PACE);
    rig.beat();
    let world = rig.server.world();
    assert_eq!(["s1", "s2", "l1", "s3"].map(|id| world.laeufe[&LaufId::new(id)].status == LaufStatus::Ended), [true, true, false, true]);
}

/// The Leitung switches it off while this person is at it: the device says no before it asks.
#[test]
fn nothing_is_put_right_without_the_right() {
    let mut rig = Rig::live(anna());
    let switch = |rig: &mut Rig, on| {
        let nord = GruppeIn::of(&rig.server.world().gruppen[&gruppe("nord")].value);
        rig.other(&lead(), Body::Gruppe { gruppe: GruppeIn { schalter: Some([(Capability::Sonderaenderung, on)].into()), ..nord } });
        rig.beat();
    };
    rig.open("a1");
    switch(&mut rig, true);
    let (_, dos) = rig.device.act(run("s1", "a1", true), rig.now);
    rig.run(dos);
    let dos = rig.device.join(Some(LaufId::new("s1")), rig.now);
    rig.run(dos);
    assert_eq!(try_mark(&mut rig, "a1", 1), Ok(()));
    rig.tick(PACE);
    rig.beat();
    switch(&mut rig, false);
    assert_eq!((marks_in(&rig, "a1"), try_mark(&mut rig, "a1", 2)), (false, Err(Reason::OhneLauf)));
}

/// An app of before marked without a Lauf. What it had not sent when it was updated arrives all the same, gathered or sent without an answer: in a Lauf of its
/// own from the first to the last mark, or in the one the person is out with. What is collected stays without one.
#[test]
fn an_update_loses_no_mark_made_without_a_lauf() {
    for out_with in [None, Some(LaufId::new("da-a1"))] {
        let mut rig = Rig::live(anna());
        rig.open("a1");
        rig.drop_connection();
        let bare = |n: usize, at| mark(house(n), Status::Completed, stamp(at, "dev"));
        let (first, last) = (rig.now - 120_000, rig.now - 60_000);
        rig.disk.0.lauf = out_with.clone();
        let sent = Body::Marks { blatt: blatt("a1"), marks: vec![bare(1, first), in_lauf("da-a1", bare(3, first))] };
        rig.disk.0.inflight.push(command("old", sent));
        rig.disk.0.marks.entry(blatt("a1")).or_default().insert(house(2), bare(2, last));
        rig.restart();
        rig.open("a1");
        assert_eq!([1, 2, 3].map(|n| rig.status("a1", n)), [Status::Completed; 3], "shown as before, without a network");
        // (killed again and again before anything was sent: it is brought home once)
        rig.restart();
        rig.restart();
        rig.tick(0);
        rig.bring();
        for _ in 0..3 {
            rig.tick(PACE);
            rig.beat();
        }
        assert_eq!([1, 2, 3].map(|n| rig.stored("a1", n)), [Some(Status::Completed); 3], "{:?}", rig.told);
        assert!(rig.told.is_empty() && rig.device.waiting() == 0, "{:?}", rig.told);
        let own: Vec<_> = rig.server.world().laeufe.values().filter(|l| l.by == "anna").map(|l| (l.houses, l.started_at, l.ended_at)).collect();
        let expected = if out_with.is_none() { vec![(2, first, Some(last))] } else { vec![] };
        assert_eq!(own, expected);
    }
}

/// An app of before left these marks without a Lauf; it is updated, started again and brings them.
fn updated(who: fm_domain::Caller, ages: [u64; 2], before: impl FnOnce(&mut Rig)) -> Rig {
    let mut rig = Rig::live(who);
    rig.open("a1");
    rig.drop_connection();
    before(&mut rig);
    let bare = |n: usize, age| mark(house(n), Status::Completed, stamp(rig.now - age, "dev"));
    let sent = Body::Marks { blatt: blatt("a1"), marks: vec![bare(1, ages[0]), in_lauf("da-a1", bare(3, ages[0]))] };
    let gathered = bare(2, ages[1]);
    rig.disk.0.inflight.push(command("old", sent));
    rig.disk.0.marks.entry(blatt("a1")).or_default().insert(house(2), gathered);
    rig.restart();
    rig.open("a1");
    rig.tick(0);
    rig.bring();
    for _ in 0..3 {
        rig.tick(PACE);
        rig.beat();
    }
    rig
}
fn arrived(rig: &mut Rig) {
    assert_eq!([1, 2, 3].map(|n| rig.stored("a1", n)), [Some(Status::Completed); 3], "{:?}", rig.told);
    assert!(rig.told.is_empty() && rig.device.waiting() == 0, "{:?}", rig.told);
}

#[test]
fn whoever_may_begin_no_lauf_brings_old_marks_in_one_of_the_others() {
    let mut who = anna();
    who.access.grants[0].minus.push(Capability::StartRun);
    let mut rig = updated(who, [120_000, 60_000], |_| {});
    arrived(&mut rig);
    assert!(rig.server.world().laeufe.values().all(|l| l.by != "anna"));
}

/// The server ends a Lauf of so long ago by itself; to end it once more would be told as a refusal.
#[test]
fn marks_older_than_a_day_arrive_without_a_notice() {
    const DAY: u64 = 24 * 60 * 60_000;
    let mut rig = updated(anna(), [3 * DAY, 2 * DAY], |_| {});
    arrived(&mut rig);
    let own: Vec<_> = rig.server.world().laeufe.values().filter(|l| l.by == "anna").map(|l| l.status).collect();
    assert_eq!(own, [LaufStatus::Ended]);
}

/// The server had the command already, only its answer was lost: what is left of it does not come under the id of the whole.
#[test]
fn a_command_that_was_split_is_no_mistake() {
    let mut rig = updated(anna(), [120_000, 60_000], |rig| {
        let whole = Body::Marks { blatt: blatt("a1"), marks: vec![in_lauf("da-a1", mark(house(9), Status::Completed, stamp(rig.now, "dev")))] };
        rig.server.submit(0, &anna(), command("old", whole), rig.now);
        rig.server.commit();
    });
    arrived(&mut rig);
}

/// Two tabs are open while the app is updated. The one that does not lead shows the marks and leaves them alone; what it had left as a note before is
/// brought home by the one that does.
#[test]
fn only_the_tab_that_leads_brings_old_marks_home() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.drop_connection();
    let bare = |n: u64| mark(house(n as usize), Status::Completed, stamp(rig.now - 60_000 / n, "dev"));
    rig.disk.0.inflight.push(command("old", Body::Marks { blatt: blatt("a1"), marks: vec![bare(1)] }));
    let mut left = fm_client::StoredOutbox::default();
    left.marks.entry(blatt("a1")).or_default().insert(house(2), bare(2));
    let note: fm_client::Untold = serde_json::from_value(serde_json::json!({ "edits": left })).expect("a note");

    let (stored, base) = rig.disk.clone();
    let mut second = Device::new(rig::frame(), anna(), "other", Config::default(), base, Some(stored.clone()), rig.now);
    second.step_back(stored.clone(), stored, rig.now);
    rig.restart();
    let dos = rig.device.take(&note, rig.now);
    rig.run(dos);
    second.mirror(rig.disk.0.clone(), rig.now);
    assert_eq!((second.status(&blatt("a1"), &house(1)), second.waiting()), (Status::Completed, rig.device.waiting()), "no command of its own");
    for _ in 0..4 {
        rig.tick(PACE);
        rig.beat();
        rig.bring();
    }
    assert_eq!([1, 2].map(|n| rig.stored("a1", n)), [Some(Status::Completed); 2], "{:?}", rig.told);
    assert!(rig.told.is_empty() && rig.device.waiting() == 0, "{:?}", rig.told);
}
