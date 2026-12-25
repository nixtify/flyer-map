//! A Lauf rests after an hour in which nothing changes, is over after a day of silence, and can be added to afterwards.
mod support;

use fm_domain::{Body, Change, Event, Join, Lauf, LaufId, LaufStatus, MarkIn, Reason, Status, Why, FORGOTTEN_AFTER_MS};
use support::*;

const MIN: u64 = 60_000;
const HOUR: u64 = 60 * MIN;

fn id() -> LaufId {
    LaufId::new("l1")
}
fn lauf(b: &Bench) -> Lauf {
    b.world.laeufe[&id()].clone()
}
fn ran(b: &Bench) -> u64 {
    lauf(b).time(b.now).ran / MIN
}
fn end() -> Body {
    Body::RunEnd { id: id(), at: None }
}
fn paused(paused: bool) -> Body {
    Body::RunUpdate { id: id(), persons: None, join: None, paused: Some(paused), at: None }
}
fn estimate(ran: u64) -> Body {
    Body::RunEstimate { id: id(), ran }
}
/// A house done in the Lauf `after` its start, brought to the server now.
fn house_done(b: &mut Bench, n: usize, after: u64) {
    b.now = b.now.max(NOW + after);
    assert_eq!(b.ok(&anna(), marks("a1", vec![in_lauf("l1", mark(house(n), Status::Completed, stamp(NOW + after, "anna")))])), (1, 0));
}
fn begun() -> Bench {
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    b
}

/// The owner's example: begun at eleven, the last house at one, nobody ended it. Two hours, whenever one looks.
#[test]
fn only_the_time_until_the_last_change_counts() {
    let mut b = begun();
    for (n, after) in [(1, 50 * MIN), (2, 100 * MIN), (3, 2 * HOUR)] {
        house_done(&mut b, n, after);
    }
    b.now = NOW + 3 * HOUR;
    assert_eq!((ran(&b), lauf(&b).rests_since(b.now)), (180, None), "an hour of silence may be a long staircase");
    b.now += 1;
    assert_eq!((ran(&b), lauf(&b).rests_since(b.now)), (120, Some(NOW + 2 * HOUR)));
    // somebody ends it hours later: that is no work
    b.now = NOW + 9 * HOUR;
    b.ok(&lead(), end());
    assert_eq!((ran(&b), lauf(&b).ended_at), (120, Some(NOW + 9 * HOUR)));
    assert_eq!(lauf(&b).rests_since(NOW + 20 * HOUR), None, "over is not at rest");
    assert_eq!(lauf(&b).time(b.now).persons, 2 * HOUR * u64::from(lauf(&b).persons));
}

#[test]
fn the_next_house_wakes_it_and_the_silence_does_not_count() {
    let mut b = begun();
    house_done(&mut b, 1, 30 * MIN);
    house_done(&mut b, 2, 3 * HOUR);
    house_done(&mut b, 3, 3 * HOUR + 20 * MIN);
    assert_eq!(ran(&b), 50);
    let persons = lauf(&b).persons;
    let clock = [(0, false), (30, true), (180, false)].map(|(min, paused)| Change { at: NOW + min * MIN, persons, paused });
    assert_eq!(lauf(&b).clock(b.now), clock);
    // ended within the hour: they were there until then
    b.now = NOW + 4 * HOUR;
    b.ok(&anna(), end());
    assert_eq!(ran(&b), 30 + 60);
}

/// A phone without a network brings its houses late: the same silences are left, in whatever order the signs arrive.
#[test]
fn what_arrives_late_shortens_the_silence_it_falls_into() {
    let signs = [40 * MIN, 95 * MIN, 150 * MIN, 5 * HOUR, 5 * HOUR + 30 * MIN];
    let mut orders = vec![[0, 1, 2, 3, 4], [3, 0, 2, 1, 4], [4, 3, 2, 1, 0], [4, 0, 1, 3, 2], [2, 4, 0, 3, 1]];
    let regung = |order: [usize; 5]| {
        let mut b = begun();
        b.now = NOW + 6 * HOUR;
        order.into_iter().for_each(|i| house_done(&mut b, i + 1, signs[i]));
        (ran(&b), lauf(&b).regung)
    };
    let first = regung(orders.remove(0));
    assert_eq!(first.0, 150 + 60, "until half past two and from five to six");
    for order in orders {
        assert_eq!(regung(order), first, "{order:?}");
    }
}

#[test]
fn a_pause_is_a_sign_and_the_number_of_people_is_none() {
    let mut b = begun();
    b.now = NOW + 50 * MIN;
    b.ok(&anna(), Body::RunUpdate { id: id(), persons: Some(5), join: Some(Join::Alle), paused: None, at: None });
    b.now = NOW + 61 * MIN;
    assert_eq!(ran(&b), 0, "nobody has done anything yet");
    // "it goes on", though nobody had said it paused
    b.ok(&anna(), paused(false));
    assert_eq!(lauf(&b).rests_since(b.now), None);
    b.now = NOW + 100 * MIN;
    b.ok(&anna(), paused(true));
    b.now = NOW + 10 * HOUR;
    b.ok(&anna(), paused(false));
    b.now += 10 * MIN;
    assert_eq!(ran(&b), 39 + 10);
}

#[test]
fn collecting_rests_only_when_somebody_says_so() {
    let mut b = Bench::furnished();
    b.ok(&admin(), run_start("l1", "h1"));
    b.now = NOW + 30 * HOUR;
    b.ok(&admin(), new_gruppe("west"));
    assert_eq!((ran(&b), lauf(&b).status), (30 * 60, LaufStatus::Active));
}

/// Nobody ends it: a day after the last sign it is over, with the next command of anybody, and its guests are out.
#[test]
fn a_forgotten_lauf_is_over_after_a_day() {
    let mut b = Bench::furnished();
    // (the Läufe of the furniture would be forgotten too; what somebody else does meanwhile is collecting, which needs none)
    for own in ["da-a1", "da-a2"] {
        b.ok(&admin(), Body::RunEnd { id: LaufId::new(own), at: None });
    }
    b.ok(&anna(), run_start("l1", "a1"));
    house_done(&mut b, 1, HOUR);
    b.now = NOW + HOUR + FORGOTTEN_AFTER_MS - 1;
    let other = |b: &mut Bench, n: usize| b.run(&admin(), one("h1", n, Status::Completed, b.now, "adm"));
    assert!(other(&mut b, 1).events.len() == 1);
    b.now += 1;
    let done = other(&mut b, 2);
    assert!(done.rights_moved && matches!(&done.events[..], [Event::MarkSet { .. }, Event::LaufEnded { .. }]), "{:?}", done.events);
    assert_eq!((lauf(&b).status, lauf(&b).ended_at, ran(&b)), (LaufStatus::Ended, Some(b.now), 60));
    assert_eq!(other(&mut b, 3).events.len(), 1, "once");
    // a phone that was out longer still brings its houses, and their time
    house_done(&mut b, 2, 90 * MIN);
    assert_eq!((lauf(&b).houses, ran(&b)), (2, 90));
    b.now += 3 * FORGOTTEN_AFTER_MS;
    assert_eq!(other(&mut b, 4).events.len(), 1, "for good");
}

/// A house brought to the forgotten Lauf itself wakes it.
#[test]
fn a_house_a_day_later_goes_on_with_it() {
    let mut b = begun();
    house_done(&mut b, 1, 10 * MIN);
    house_done(&mut b, 2, 40 * HOUR);
    assert_eq!((lauf(&b).status, ran(&b)), (LaufStatus::Active, 10));
}

/// What the lead says stands: no silence is taken off it any more.
#[test]
fn a_silence_can_be_put_right() {
    let mut b = begun();
    house_done(&mut b, 1, 10 * MIN);
    house_done(&mut b, 2, 4 * HOUR);
    b.now = NOW + 6 * HOUR;
    b.ok(&anna(), end());
    assert_eq!(ran(&b), 10);
    let (uhr, end) = (lauf(&b).changes(), lauf(&b).ended_at);
    let correct = |uhr: &[Change]| Body::RunCorrect { id: id(), seen: lauf(&b).changes(), uhr: uhr.to_vec(), ended_at: end };
    let whole = correct(&uhr);
    b.ok(&lead(), whole.clone());
    assert_eq!(ran(&b), 6 * 60, "they carried flyers all day");
    assert_eq!(b.ok(&lead(), whole), (0, 1), "said again, nothing changes");
}

#[test]
fn houses_are_added_to_an_ended_lauf_on_purpose_and_say_nothing_about_its_time() {
    let mut b = begun();
    house_done(&mut b, 1, 30 * MIN);
    assert_eq!(b.no(&anna(), estimate(HOUR)), Reason::RunActive);
    b.ok(&anna(), end());
    let clock = lauf(&b).clock(b.now);
    b.now = NOW + 5 * HOUR;
    let add = |n: usize, by: &str, nachtrag| {
        let mark = in_lauf("l1", mark(house(n), Status::Completed, stamp(NOW + 5 * HOUR, by)));
        marks("a1", vec![MarkIn { nachtrag, ..mark }])
    };
    b.ok(&anna(), add(2, "anna", true));
    assert_eq!((lauf(&b).houses, ran(&b), lauf(&b).status), (2, 30, LaufStatus::Ended));
    assert_eq!(lauf(&b).clock(b.now), clock, "nothing after its end");
    let as_shown = Body::RunCorrect { id: id(), seen: lauf(&b).changes(), uhr: clock.clone(), ended_at: lauf(&b).ended_at };
    b.ok(&lead(), as_shown);
    b.ok(&anna(), add(3, "anna", false));
    assert_eq!((lauf(&b).houses, ran(&b)), (3, 30), "not on purpose, within a day: a phone that had not heard of the end");
    assert_eq!((lauf(&b).clock(b.now), lauf(&b).ended_at), (clock, Some(NOW + 30 * MIN)), "nothing after its end");
    b.ok(&anna(), estimate(45 * MIN));
    let time = lauf(&b).time(b.now);
    assert_eq!((time.ran, time.geschaetzt, time.persons), (75 * MIN, 45 * MIN, 75 * MIN * u64::from(lauf(&b).persons)));
    assert_eq!(b.ok(&anna(), estimate(45 * MIN)), (0, 1));
    assert_eq!(b.no(&anna(), estimate(24 * HOUR + 1)), Reason::BadValue);
    b.ok(&anna(), estimate(0));
    assert_eq!(ran(&b), 30);
    b.now = NOW + 30 * HOUR;
    let late = in_lauf("l1", mark(house(4), Status::Completed, stamp(b.now, "anna")));
    assert_eq!(b.refused(&anna(), marks("a1", vec![late])), [Reason::RunEnded], "a day later only on purpose");
    assert_eq!(lauf(&b).houses, 3);
}

/// Adding is for whoever may start a Lauf there; a guest who hands in late does not reach it.
#[test]
fn who_may_not_start_a_lauf_adds_nothing() {
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    b.ok(&anna(), end());
    let mut short = anna();
    short.access.grants[0].minus.push(fm_rights::Capability::StartRun);
    assert_eq!(b.no(&short, estimate(HOUR)), forbidden(Why::MissingCapability));
    b.now += HOUR;
    let add = marks("a1", vec![MarkIn { nachtrag: true, ..in_lauf("l1", mark(house(1), Status::Completed, stamp(NOW + 1, "short"))) }]);
    b.ok(&short, add);
    assert_eq!(lauf(&b).houses, 0);
    assert!(matches!(b.no(&guest("gast", &["l1"]), estimate(HOUR)), Reason::Forbidden { .. }));
    assert!(matches!(b.no(&ben(), estimate(HOUR)), Reason::Forbidden { .. }));
}

#[test]
fn what_was_stored_before_silence_was_kept_runs_through() {
    let old = r#"{"id":"l1","gebiet":"a1","persons":2,"join":"team","status":"active","started_at":0,"houses":0,"by":"adam","rev":1}"#;
    let old: Lauf = serde_json::from_str(old).expect("a Lauf as it was stored");
    assert_eq!((old.time(5 * HOUR).ran, old.rests_since(5 * HOUR)), (5 * HOUR, None));
    assert!(!serde_json::to_string(&old).expect("text").contains("geschaetzt"));
}

/// A phone whose clock is ahead makes no time that has not been.
#[test]
fn a_sign_of_the_future_is_one_of_now() {
    let mut b = begun();
    b.ok(&anna(), marks("a1", vec![in_lauf("l1", mark(house(1), Status::Completed, stamp(NOW + MIN, "anna")))]));
    b.now = NOW + 2 * HOUR;
    assert_eq!(ran(&b), 0);
}
