//! The rules of a Lauf: its clock with pauses and the number of people, several at once in one Gebiet, and which marks were made in which.
mod support;

use fm_domain::{Body, Change, Event, Join, Lauf, LaufId, LaufStatus, Reason, Status, Verdict, Why};
use support::*;

const MIN: u64 = 60_000;
const HOUR: u64 = 60 * MIN;

fn id(text: &str) -> LaufId {
    LaufId::new(text)
}
fn lauf(b: &Bench, text: &str) -> Lauf {
    b.world.laeufe[&id(text)].clone()
}
fn people(text: &str, persons: u16) -> Body {
    Body::RunUpdate { id: id(text), persons: Some(persons), join: None, paused: None, at: None }
}
fn pause(text: &str, paused: bool) -> Body {
    Body::RunUpdate { id: id(text), persons: None, join: None, paused: Some(paused), at: None }
}
fn end(text: &str) -> Body {
    Body::RunEnd { id: id(text), at: None }
}
fn resume(text: &str) -> Body {
    Body::RunResume { id: id(text), at: None }
}
fn done(n: u32, wall: u64, by: &str, run: &str) -> Body {
    marks("a1", vec![in_lauf(run, mark(house(n as usize), Status::Completed, stamp(wall, by)))])
}

/// Two hours with three people and one with four make ten Personenstunden; the pause in between makes none.
#[test]
fn the_clock_counts_every_person_and_no_pause() {
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    assert_eq!(lauf(&b, "l1").gruppe, Some(gruppe("nord")), "it is the work of the Gruppe that has the Gebiet");
    b.now += HOUR;
    b.ok(&anna(), pause("l1", true));
    assert!(lauf(&b, "l1").is_paused());
    b.now += 30 * MIN;
    assert_eq!(lauf(&b, "l1").time(b.now).ran, HOUR, "it stands still");
    b.ok(&anna(), pause("l1", false));
    b.now += HOUR;
    b.ok(&anna(), done(1, b.now, "anna", "l1"));
    b.ok(&anna(), people("l1", 4));
    assert_eq!(b.ok(&anna(), people("l1", 4)), (0, 1), "said again, nothing changes");
    b.now += HOUR;
    let time = lauf(&b, "l1").time(b.now);
    assert_eq!((time.ran, time.persons), (3 * HOUR, 10 * HOUR));
    b.ok(&anna(), end("l1"));
    assert_eq!(lauf(&b, "l1").time(b.now + 9 * HOUR), time, "it has ended");
    assert_eq!(b.no(&anna(), people("l1", 2)), Reason::RunEnded);
}

#[test]
fn a_lauf_stored_before_there_was_a_clock_ran_through() {
    let old = r#"{"id":"l1","gebiet":"a1","persons":2,"join":"team","status":"ended","started_at":1000,"ended_at":5000,"houses":0,"by":"adam","rev":1}"#;
    let old: Lauf = serde_json::from_str(old).expect("a Lauf as it was stored");
    assert_eq!((old.time(9_000).ran, old.time(9_000).persons, old.gruppe), (4_000, 8_000, None));
}

/// The phone was offline: what it says about when counts, as long as it can be true.
#[test]
fn the_time_is_the_one_on_the_device_within_what_can_be() {
    let mut b = Bench::furnished();
    let start = |at: u64| match run_start("l1", "a1") {
        Body::RunStart { run } => Body::RunStart { run: fm_domain::LaufIn { at: Some(at), ..run } },
        _ => unreachable!(),
    };
    b.ok(&anna(), start(NOW - 3 * HOUR));
    assert_eq!(lauf(&b, "l1").started_at, NOW - 3 * HOUR);
    let at = |at| Body::RunUpdate { id: id("l1"), persons: Some(5), join: None, paused: None, at: Some(at) };
    b.ok(&anna(), at(NOW - 4 * HOUR));
    assert_eq!(lauf(&b, "l1").changes(), [Change { at: NOW - 3 * HOUR, persons: 5, paused: false }], "not before it began");
    b.ok(&anna(), Body::RunEnd { id: id("l1"), at: Some(NOW + HOUR) });
    assert_eq!(lauf(&b, "l1").ended_at, Some(NOW), "not in the future");
    let mut b = Bench::furnished();
    b.ok(&anna(), start(1));
    assert_eq!(lauf(&b, "l1").started_at, NOW - fm_domain::judge::RESUME_WITHIN_MS, "a day back at most");
}

/// Two phones, one of them offline for a while: what it says late is put where it belongs, and what the other has said since stays.
#[test]
fn what_is_said_late_is_put_at_its_time() {
    let at = |b: &Bench| lauf(b, "l1").changes().iter().map(|c| (c.at - NOW, c.persons, c.paused)).collect::<Vec<_>>();
    let late = |hours: u64, persons, paused| Body::RunUpdate { id: id("l1"), persons, join: None, paused, at: Some(NOW + hours * HOUR) };
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    b.now = NOW + 4 * HOUR;
    b.ok(&lead(), people("l1", 5));
    b.now = NOW + 6 * HOUR;
    let begun = lauf(&b, "l1").uhr[0].persons;
    b.ok(&anna(), late(1, Some(begun + 1), None));
    assert_eq!(at(&b), [(0, begun, false), (HOUR, begun + 1, false), (4 * HOUR, 5, false)], "until the other changed it");
    b.ok(&anna(), late(2, None, Some(true)));
    assert!(lauf(&b, "l1").is_paused(), "nobody went on since");
    b.ok(&anna(), late(3, None, Some(false)));
    let whole = [(0, begun, false), (HOUR, begun + 1, false), (2 * HOUR, begun + 1, true), (3 * HOUR, begun + 1, false), (4 * HOUR, 5, false)];
    assert_eq!(at(&b), whole, "the pause is there, and the five people too");
    // an end said late: somebody was still out at four
    b.ok(&anna(), Body::RunEnd { id: id("l1"), at: Some(NOW + HOUR) });
    assert_eq!(lauf(&b, "l1").ended_at, Some(NOW + 4 * HOUR), "it ends with the last change known");
    // what was before the end is still taken, for a day
    assert_eq!(b.no(&anna(), late(4, Some(9), None)), Reason::RunEnded);
    b.ok(&anna(), late(0, Some(7), None));
    assert_eq!((at(&b)[0], lauf(&b, "l1").status), ((0, 7, false), LaufStatus::Ended));
    b.now = NOW + 4 * HOUR + fm_domain::judge::RESUME_WITHIN_MS + 1;
    assert_eq!(b.no(&anna(), late(0, Some(8), None)), Reason::RunEnded);
}

#[test]
fn several_laeufe_run_in_one_gebiet_and_each_counts_its_own_houses() {
    let mut b = Bench::furnished();
    // only the two of this test are under way there
    b.ok(&anna(), end("da-a1"));
    b.ok(&anna(), run_start("l1", "a1"));
    b.ok(&lead(), run_start("l2", "a1"));
    assert_eq!(b.no(&admin(), run_start("l1", "a2")), Reason::Exists);
    assert_eq!(b.no(&viewer(), run_start("l3", "a1")), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&admin(), Body::GebietRemove { id: gebiet("a1"), base_rev: 1 }), Reason::InUse);
    let first = b.run(&anna(), done(1, NOW, "anna", "l1"));
    assert!(matches!(first.events.as_slice(), [Event::MarkSet { lauf: Some(_), .. }, Event::LaufSet { lauf, .. }] if lauf.houses == 1));
    b.ok(&lead(), done(2, NOW, "lea", "l2"));
    let none = Body::Marks { blatt: blatt("a1"), marks: vec![mark(house(3), Status::Completed, stamp(NOW, "anna"))] };
    assert_eq!(b.refused(&anna(), none), [Reason::OhneLauf]);
    let houses = |b: &Bench| (lauf(b, "l1").houses, lauf(b, "l2").houses);
    assert_eq!(houses(&b), (1, 1), "the third was made in none, so it is not taken");
    assert_eq!(b.ok(&anna(), done(1, NOW, "anna", "l1")), (0, 1));
    assert_eq!(houses(&b), (1, 1), "sent twice, counted once");
    b.ok(&lead(), done(1, NOW + 1, "lea", "l2"));
    assert_eq!(houses(&b), (0, 2), "the later mark says who did the house");
    b.ok(&anna(), marks("a1", vec![in_lauf("l1", mark(house(1), Status::Open, stamp(NOW + 2, "anna")))]));
    assert_eq!(houses(&b), (0, 1), "undone");
}

/// A house is marked in a Lauf it can have been made in, or not at all. A phone without a network has not heard of an end: for a day after it, what
/// it marks still counts.
#[test]
fn a_mark_is_taken_only_in_a_lauf_it_can_have_been_made_in() {
    const DAY: u64 = fm_domain::judge::RESUME_WITHIN_MS;
    let mut b = Bench::furnished();
    b.ok(&lead(), run_start("l1", "a1"));
    b.now = NOW + HOUR;
    b.ok(&lead(), end("l1"));
    b.now = NOW + 2 * HOUR;
    let of = |b: &Bench, n: usize| b.sheet("a1").marks.get(&house(n)).map(|m| m.lauf.clone());
    assert_eq!(b.ok(&anna(), done(1, NOW + 30 * MIN, "late", "l1")), (1, 0));
    assert_eq!((of(&b, 1), lauf(&b, "l1").houses), (Some(Some(id("l1"))), 1), "a phone that was offline: made before the end");
    assert_eq!(b.ok(&anna(), done(2, NOW + HOUR + 1, "anna", "l1")), (1, 0));
    assert_eq!((of(&b, 2), lauf(&b, "l1").houses), (Some(Some(id("l1"))), 2), "made after an end it had not heard of");
    assert_eq!(b.refused(&anna(), done(3, NOW, "anna", "nix")), [Reason::OhneLauf]);
    // another Gebiet's, and a private one
    b.ok(&ben(), run_start("l2", "a2"));
    assert_eq!(b.refused(&anna(), done(4, NOW, "anna", "l2")), [Reason::OhneLauf]);
    b.ok(&lead(), run_start("l3", "a1"));
    b.ok(&lead(), Body::RunUpdate { id: id("l3"), persons: None, join: Some(Join::Privat), paused: None, at: None });
    assert_eq!(b.refused(&anna(), done(5, NOW, "anna", "l3")), [Reason::OhneLauf], "a private one is not there");
    b.ok(&lead(), done(6, NOW, "lea", "l3"));
    assert_eq!([3, 4, 5].map(|n| of(&b, n)), [None, None, None], "what is refused is not stored");
    assert_eq!(of(&b, 6), Some(Some(id("l3"))));
    // a day after the end it is too late, unless it is added on purpose
    let end_at = NOW + HOUR;
    b.now = end_at + DAY + 2;
    assert_eq!(b.ok(&anna(), done(7, end_at + DAY, "anna", "l1")), (1, 0));
    assert_eq!(b.refused(&anna(), done(8, end_at + DAY + 1, "anna", "l1")), [Reason::RunEnded]);
    let added = in_lauf("l1", mark(house(8), Status::Completed, stamp(end_at + DAY + 1, "anna")));
    assert_eq!(b.ok(&anna(), marks("a1", vec![fm_domain::MarkIn { nachtrag: true, ..added }])), (1, 0));
    assert_eq!(lauf(&b, "l1").houses, 4);
}

/// Going on with an ended Lauf (FEATURES.md D1, "nachtragen"): within a day of its end, by who may start one. What was between was a pause.
#[test]
fn an_ended_lauf_is_gone_on_with_after_a_pause() {
    let mut b = Bench::furnished();
    b.ok(&lead(), run_start("l1", "a1"));
    assert_eq!(b.no(&lead(), resume("l1")), Reason::RunActive, "it runs");
    b.now += HOUR;
    b.ok(&lead(), end("l1"));
    b.now += 2 * HOUR;
    assert_eq!(b.no(&viewer(), resume("l1")), forbidden(Why::MissingCapability));
    assert_eq!(b.ok(&anna(), resume("l1")), (1, 0), "a member may, as for starting");
    b.now += HOUR;
    let l = lauf(&b, "l1");
    assert_eq!((l.status, l.ended_at, l.time(b.now).ran), (LaufStatus::Active, None, 2 * HOUR));
    b.ok(&lead(), end("l1"));
    b.now += fm_domain::judge::RESUME_WITHIN_MS + 1;
    assert_eq!(b.no(&lead(), resume("l1")), Reason::RunEnded, "more than a day ago");
    let said = |at| Body::RunResume { id: id("l1"), at: Some(at) };
    let ended_at = lauf(&b, "l1").ended_at.expect("ended");
    b.now += 2 * HOUR;
    assert_eq!(b.ok(&lead(), said(ended_at + 3 * HOUR)), (1, 0), "a phone that was offline went on in time");
    b.ok(&lead(), end("l1"));
    let ended_at = lauf(&b, "l1").ended_at.expect("ended");
    b.now += 365 * 24 * HOUR;
    assert_eq!(b.no(&lead(), said(ended_at)), Reason::RunEnded, "but a device cannot say that a year ago was in time");
}

#[test]
fn a_lauf_of_a_deleted_gebiet_is_not_gone_on_with() {
    let mut b = Bench::furnished();
    b.ok(&lead(), run_start("l1", "a1"));
    b.ok(&lead(), end("l1"));
    b.ok(&lead(), end("da-a1"));
    b.ok(&admin(), Body::GebietRemove { id: gebiet("a1"), base_rev: 1 });
    assert_eq!(b.no(&admin(), resume("l1")), Reason::Deleted);
}

/// Of two ends the earlier counts, but not one from before the Lauf was gone on with.
#[test]
fn an_end_said_late_does_not_undo_what_came_after_it() {
    // (all within the hour after which a silence would count as a pause)
    const STEP: u64 = 5 * MIN;
    let mut b = Bench::furnished();
    let end_at = |hours: u64| Body::RunEnd { id: id("l1"), at: Some(NOW + hours * STEP) };
    b.ok(&anna(), run_start("l1", "a1"));
    b.now = NOW + 2 * STEP;
    b.ok(&lead(), end("l1"));
    b.now = NOW + 3 * STEP;
    b.ok(&lead(), resume("l1"));
    b.now = NOW + 8 * STEP;
    b.ok(&lead(), end("l1"));
    assert_eq!(b.no(&anna(), end_at(1)), Reason::RunEnded);
    assert_eq!(lauf(&b, "l1").time(b.now).ran, 7 * STEP);
    b.ok(&anna(), end_at(5));
    assert_eq!(lauf(&b, "l1").time(b.now).ran, 4 * STEP);
}

/// Somebody forgot to stop the clock: the lead puts it right, and what counts for the Lauf stays.
#[test]
fn the_lead_puts_the_times_right_afterwards() {
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    b.ok(&anna(), done(1, NOW, "anna", "l1"));
    b.now += 5 * HOUR;
    let at = |at, persons| Change { at, persons, paused: false };
    let shown = lauf(&b, "l1").changes();
    let correct = |uhr: Vec<Change>, ended_at| Body::RunCorrect { id: id("l1"), seen: shown.clone(), uhr, ended_at };
    let right = vec![at(NOW - HOUR, 3), at(NOW, 2)];
    assert_eq!(b.no(&lead(), correct(right.clone(), Some(NOW))), Reason::RunActive, "it is not over");
    b.ok(&anna(), end("l1"));
    assert_eq!(b.no(&anna(), correct(right.clone(), Some(NOW + HOUR))), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&lead(), correct(right.clone(), None)), Reason::RunEnded);
    for (uhr, ended_at) in [
        (vec![], NOW),
        (vec![at(NOW, 2), at(NOW - HOUR, 3)], NOW + HOUR),
        (right.clone(), NOW - 1),
        (right.clone(), NOW + 6 * HOUR),
        (vec![at(NOW, 1_000)], NOW + HOUR),
        (vec![at(0, 2)], NOW + HOUR),
    ] {
        assert_eq!(b.no(&lead(), correct(uhr.clone(), Some(ended_at))), Reason::BadValue, "{uhr:?} {ended_at}");
    }
    assert_eq!(b.ok(&lead(), correct(right.clone(), Some(NOW + HOUR))), (1, 0));
    let l = lauf(&b, "l1");
    assert_eq!((l.started_at, l.persons, l.houses, l.time(b.now).persons), (NOW - HOUR, 2, 1, 5 * HOUR));
    assert_eq!(b.ok(&lead(), correct(right, Some(NOW + HOUR))), (0, 1));
    assert_eq!(b.no(&lead(), correct(vec![at(NOW, 2)], Some(NOW + HOUR))), Reason::RevMismatch { current: l.rev }, "they saw another clock");
}

#[test]
fn the_clock_does_not_grow_without_end() {
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    let limit = fm_domain::limits::MAX_RUN_CHANGES;
    for n in 1..limit {
        b.now += 1;
        b.ok(&anna(), people("l1", (n % 2) as u16));
    }
    b.now += 1;
    let more = b.run(&anna(), people("l1", 7));
    assert_eq!(more.verdict, Verdict::rejected(Reason::LimitReached { limit: limit as u32 }));
    assert_eq!(b.ok(&anna(), end("l1")), (1, 0), "it can still end");
}
