//! A Sonderänderung: what somebody puts right in a Gebiet that is distributed in, outside every Lauf. It is begun on purpose, by who may, is theirs alone and
//! stands in the history with its houses and its moment, never as an outing.
mod support;

use fm_domain::{judge, Body, Caller, Ctx, Event, GruppeIn, Join, Key, Lauf, LaufId, LaufIn, LaufStatus, Reason, Status, Why, FORGOTTEN_AFTER_MS};
use fm_rights::Capability;
use support::*;

fn id() -> LaufId {
    LaufId::new("s1")
}
fn start_in(g: &str) -> Body {
    Body::RunStart { run: LaufIn { id: id(), blatt: blatt(g), persons: 7, join: Join::Alle, sonder: true, at: None } }
}
fn begun() -> Bench {
    let mut b = Bench::furnished();
    b.ok(&lead(), start_in("a1"));
    b
}
fn it(b: &Bench) -> &Lauf {
    &b.world.laeufe[&id()]
}
fn end() -> Body {
    Body::RunEnd { id: id(), at: None }
}
fn house_by(n: usize, who: &Caller) -> Body {
    marks("a1", vec![in_lauf("s1", mark(house(n), Status::Completed, stamp(NOW, &who.principal)))])
}

#[test]
fn it_is_begun_by_who_may_and_only_where_is_distributed() {
    let mut b = Bench::furnished();
    assert_eq!(b.no(&anna(), start_in("a1")), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&admin(), start_in("a1!e")), Reason::WrongArt, "collecting asks for no Lauf");
    let mut trusted = anna();
    trusted.access.grants[0].plus.push(Capability::Sonderaenderung);
    b.ok(&trusted, start_in("a1"));
    assert_eq!((it(&b).sonder, it(&b).persons, it(&b).join), (true, 1, Join::Privat), "whatever the device says");
    // who may put right need not be one who may start a Lauf
    trusted.access.grants[0].minus.push(Capability::StartRun);
    b.ok(&trusted, end());
}

#[test]
fn it_is_of_one_person_and_counts_its_houses() {
    let mut b = begun();
    b.ok(&lead(), house_by(1, &lead()));
    assert_eq!(it(&b).houses, 1);
    assert_eq!(b.refused(&anna(), house_by(2, &anna())), [Reason::OhneLauf], "for others it is not there");
    assert_eq!(b.no(&anna(), end()), Reason::NotFound);
    let events = b.run(&lead(), end()).events;
    assert!(matches!(&events[..], [Event::LaufEnded { lauf }] if lauf.sonder && lauf.houses == 1));
    let sees = |who: &Caller| Ctx::new(&b.frame.org, &b.frame.aktion, who, &b.world, b.now, &b.frame.limits).sees_lauf(&b.world, it(&b));
    assert!(sees(&anna()) && sees(&ben()), "finished, it is in the history");
}

/// There is nobody to count, to let in or to go on with, and no time to put right.
#[test]
fn nothing_of_an_outing_is_asked_of_it() {
    let mut b = begun();
    let update = |persons, join, paused| Body::RunUpdate { id: id(), persons, join, paused, at: None };
    for body in [update(Some(3), None, None), update(None, Some(Join::Team), None), update(None, None, Some(true))] {
        assert_eq!(b.no(&lead(), body), Reason::BadValue);
    }
    let who = lead();
    let cx = Ctx::new(&b.frame.org, &b.frame.aktion, &who, &b.world, b.now, &b.frame.limits);
    assert_eq!(judge::guest(&b.world, &cx, &id()), Err(Reason::BadValue));
    b.ok(&lead(), end());
    let correct = Body::RunCorrect { id: id(), seen: it(&b).changes(), uhr: it(&b).changes(), ended_at: it(&b).ended_at };
    for body in [Body::RunResume { id: id(), at: None }, Body::RunEstimate { id: id(), ran: 60_000 }, correct] {
        assert_eq!(b.no(&lead(), body), Reason::BadValue);
    }
}

#[test]
fn a_forgotten_one_is_finished_after_a_day() {
    let mut b = begun();
    b.now = NOW + FORGOTTEN_AFTER_MS;
    b.ok(&admin(), new_gruppe("west"));
    assert_eq!(it(&b).status, LaufStatus::Ended);
}

/// The lead lets the Members of the Gruppe do it, as with every switch.
#[test]
fn a_gruppe_has_it_switched_on() {
    let mut b = Bench::furnished();
    let schalter = Some([(Capability::Sonderaenderung, true)].into());
    let gruppe = GruppeIn { schalter, ..GruppeIn::of(&b.world.gruppen[&gruppe("nord")].value) };
    b.ok(&lead(), Body::Gruppe { gruppe });
    b.ok(&anna(), start_in("a1"));
    assert_eq!(it(&b).by, anna().principal.to_string());
}

/// How much was put right: every house that has its status from it, also one that is open again. One that ended without a change is no history.
#[test]
fn it_counts_whatever_it_changed() {
    let mut b = begun();
    assert!(!it(&b).changed_nothing(), "it has only just begun");
    b.now += 60_000;
    b.ok(&admin(), end());
    assert!(it(&b).changed_nothing());
    let mut b = begun();
    b.ok(&anna(), one("a1", 1, Status::Completed, NOW, "anna"));
    b.now += 1;
    b.ok(&lead(), marks("a1", vec![in_lauf("s1", mark(house(1), Status::Open, stamp(b.now, "lea")))]));
    b.ok(&lead(), end());
    assert_eq!((it(&b).houses, it(&b).changed_nothing()), (1, false));
}

/// A street is a change as well, and so is a mark that comes after the end (the phone was without a network).
#[test]
fn a_street_and_what_comes_late_are_changes_too() {
    let mut b = begun();
    b.ok(&lead(), marks("a1", vec![in_lauf("s1", mark(Key::segment("w1:0"), Status::Completed, stamp(b.now, "lea")))]));
    b.now += 60_000;
    b.ok(&lead(), end());
    assert_eq!((it(&b).houses, it(&b).changed_nothing()), (0, false));
    let mut b = begun();
    let then = b.now;
    b.now += 60_000;
    b.ok(&lead(), end());
    assert!(it(&b).changed_nothing());
    b.ok(&lead(), marks("a1", vec![in_lauf("s1", mark(house(1), Status::Completed, stamp(then + 1, "lea")))]));
    assert_eq!((it(&b).houses, it(&b).changed_nothing()), (1, false));
}

/// The switch goes off while one is under way: nothing more is marked in it, and its person can still finish it.
#[test]
fn once_the_right_is_gone_it_can_only_be_ended() {
    let mut b = Bench::furnished();
    let mut trusted = anna();
    trusted.access.grants[0].plus.push(Capability::Sonderaenderung);
    b.ok(&trusted, start_in("a1"));
    b.ok(&trusted, house_by(1, &trusted));
    assert_eq!(b.refused(&anna(), house_by(2, &anna())), [forbidden(Why::MissingCapability)]);
    b.ok(&anna(), end());
    assert_eq!((it(&b).status, it(&b).houses), (LaufStatus::Ended, 1));
}
