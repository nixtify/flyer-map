//! Collecting in a Gebiet together: anybody takes it over or joins, nobody has to let them in, and it is free when the last has left.
mod support;

use fm_domain::{effective, Art, Body, CollectIn, Counts, Event, Join, Lauf, LaufId, LaufStatus, Reason, Sammelstand, Status, Verdict, Why, World};
use fm_rights::Capability;
use support::*;

const MIN: u64 = 60_000;

fn lauf(b: &Bench, id: &str) -> Lauf {
    b.world.laeufe[&LaufId::new(id)].clone()
}
fn at_it(b: &Bench, id: &str) -> Vec<String> {
    lauf(b, id).dabei().map(|m| m.wer.clone()).collect()
}
fn stand(b: &Bench, g: &str) -> Option<Sammelstand> {
    b.world.sammelstand(b.world.gebiet(&gebiet(g)).expect("a Gebiet"))
}
fn collect_at(id: &str, g: &str, persons: u16, at: u64) -> Body {
    Body::Collect(CollectIn { gebiet: gebiet(g), lauf: LaufId::new(id), persons, at: Some(at) })
}
fn done_by(who: &str, g: &str, n: usize, wall: u64) -> Body {
    one(g, n, Status::Completed, wall, who)
}
/// A mark that is refused on its own, because its time is after what the caller had to do with the Gebiet.
fn too_late(b: &mut Bench, who: &fm_domain::Caller, body: Body) -> Reason {
    match b.run(who, body).verdict {
        Verdict::Accepted { applied: 0, refused, .. } => refused[0].reason.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn taking_a_gebiet_over_starts_a_lauf_and_the_next_one_joins_it() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    assert_eq!(stand(&b, "h1"), Some(Sammelstand::Frei));
    assert_eq!(b.no(&hugo, done_by("hugo", "h1", 1, NOW)), forbidden(Why::MissingCapability), "looking is not working");
    assert_eq!(b.ok(&hugo, collect_at("s1", "h1", 2, NOW)), (1, 0));
    assert_eq!((stand(&b, "h1"), at_it(&b, "s1"), lauf(&b, "s1").persons), (Some(Sammelstand::Uebernommen), vec!["hugo".to_string()], 2));
    assert_eq!(b.no(&heidi, done_by("heidi", "h1", 1, NOW)), forbidden(Why::MissingCapability), "she is not at it yet");
    b.now += 10 * MIN;
    let joined = b.run(&heidi, collect("s2", "h1"));
    assert!(matches!(&joined.events[..], [Event::LaufSet { moved: false, .. }]) && joined.rights_moved, "{joined:?}");
    assert_eq!((at_it(&b, "s1"), lauf(&b, "s1").persons, b.world.laeufe.len()), (vec!["hugo".into(), "heidi".into()], 3, 1), "one Lauf, not two");
    assert_eq!(b.ok(&heidi, collect("s3", "h1")), (0, 1), "she is at it already");
    // both work in it, and what they do counts for the one Lauf, also by the name heidi's device gave it without a network
    assert_eq!(b.ok(&hugo, marks("h1", vec![in_lauf("s1", mark(house(1), Status::Completed, stamp(b.now, "hugo")))])), (1, 0));
    assert_eq!(b.ok(&heidi, marks("h1", vec![in_lauf("s2", mark(house(2), Status::Completed, stamp(b.now, "heidi")))])), (1, 0));
    assert_eq!(lauf(&b, "s1").houses, 2);
    assert_eq!(b.no(&hugo, done_by("hugo", "h2", 1, b.now)), forbidden(Why::MissingCapability), "only in the Gebiet they took");
}

#[test]
fn whoever_leaves_goes_alone_and_the_last_one_frees_the_gebiet() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    b.ok(&hugo, collect_at("s1", "h1", 2, NOW));
    b.ok(&heidi, collect("s2", "h1"));
    b.ok(&hugo, done_by("hugo", "h1", 1, NOW));
    b.now += 5 * MIN;
    assert_eq!(b.ok(&hugo, release("h1")), (1, 0));
    assert_eq!((at_it(&b, "s1"), lauf(&b, "s1").persons, stand(&b, "h1")), (vec!["heidi".into()], 1, Some(Sammelstand::Uebernommen)));
    assert_eq!(b.no(&hugo, release("h1")), Reason::NotCollected);
    let after = b.now + 1;
    assert_eq!(too_late(&mut b, &hugo, done_by("hugo", "h1", 2, after)), Reason::RunEnded, "what he does after leaving is not collecting along");
    b.now += 5 * MIN;
    b.ok(&heidi, release("h1"));
    assert_eq!((lauf(&b, "s1").status, lauf(&b, "s1").ended_at, stand(&b, "h1")), (LaufStatus::Ended, Some(b.now), Some(Sammelstand::Frei)));
    assert_eq!(b.sheet("h1").counts(), Counts { marks: 1, notes: 0 }, "what was done stays");
    // the next one goes on from there with a Lauf of their own
    b.ok(&hugo, collect("s4", "h1"));
    assert_eq!((at_it(&b, "s4"), lauf(&b, "s1").status), (vec!["hugo".into()], LaufStatus::Ended));
}

#[test]
fn a_mark_from_before_leaving_still_arrives() {
    let mut b = Bench::furnished();
    let hugo = helper("hugo");
    b.ok(&hugo, collect("s1", "h1"));
    b.now += 60 * MIN;
    b.ok(&hugo, release("h1"));
    b.now += 60 * MIN;
    assert_eq!(b.ok(&hugo, marks("h1", vec![in_lauf("s1", mark(house(1), Status::Completed, stamp(NOW + 50 * MIN, "hugo")))])), (1, 0));
    assert_eq!(lauf(&b, "s1").houses, 1);
    b.now += 61 * MIN;
    assert_eq!(b.no(&hugo, done_by("hugo", "h1", 2, NOW + 55 * MIN)), forbidden(Why::MissingCapability), "two hours, not longer");
}

#[test]
fn one_gebiet_at_a_time_but_for_who_runs_the_aktion() {
    let mut b = Bench::furnished();
    let hugo = helper("hugo");
    b.ok(&hugo, collect("s1", "h1"));
    assert_eq!(b.no(&hugo, collect("s2", "h2")), Reason::Elsewhere);
    b.ok(&helper("heidi"), collect("s3", "h2"));
    assert_eq!(b.no(&hugo, collect("s2", "h2")), Reason::Elsewhere, "nor to join there");
    b.ok(&hugo, release("h1"));
    assert_eq!(b.ok(&hugo, collect("s2", "h2")), (1, 0));
    b.ok(&admin(), collect("s4", "h1"));
    assert_eq!(b.ok(&admin(), collect("s5", "h2")), (1, 0));
    assert_eq!(b.world.laeufe.values().filter(|l| l.is_dabei(&admin().principal)).count(), 2);
}

#[test]
fn whoever_runs_the_aktion_frees_a_forgotten_gebiet() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    b.ok(&hugo, collect("s1", "h1"));
    b.now += 26 * 60 * MIN;
    b.ok(&admin(), new_gruppe("west"));
    assert_eq!(stand(&b, "h1"), Some(Sammelstand::Uebernommen), "nothing frees it by itself");
    let end = Body::RunEnd { id: LaufId::new("s1"), at: None };
    assert_eq!(b.no(&heidi, end.clone()), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&hugo, end.clone()), forbidden(Why::MissingCapability), "a Helper leaves, and does not send the others away");
    b.ok(&admin(), end);
    assert_eq!((stand(&b, "h1"), at_it(&b, "s1").len()), (Some(Sammelstand::Frei), 0));
}

#[test]
fn a_gebiet_that_cannot_be_taken_says_why() {
    let mut b = Bench::furnished();
    let hugo = helper("hugo");
    assert_eq!(b.no(&hugo, collect("s1", "h")), Reason::NotLeaf);
    assert_eq!(b.no(&hugo, collect("s1", "nope")), Reason::NotFound);
    assert_eq!(b.no(&hugo, collect("", "h1")), Reason::BadId, "what an old app sent");
    assert_eq!(b.no(&viewer(), collect("s1", "h1")), forbidden(Why::MissingCapability));
    b.ok(&hugo, collect("s1", "h1"));
    assert_eq!(b.no(&admin(), Body::GebietRemove { id: gebiet("h1"), base_rev: 1 }), Reason::InUse);
    assert_eq!(b.no(&helper("heidi"), collect("s1", "h2")), Reason::Exists, "that name is taken");
}

/// `a1` is distributed by nord, and nobody was given the collecting: then it is everybody's, also of the other Gruppe.
#[test]
fn a_gruppe_collects_where_nobody_else_was_given_it() {
    let mut b = Bench::furnished();
    assert_eq!(b.no(&anna(), collect("s1", "a1")), forbidden(Why::OutOfScope), "taking it over never shows what one could not see before");
    let mut anna = anna();
    anna.access.grants.extend(viewer().access.grants);
    b.ok(&anna, collect("s1", "a1"));
    assert_eq!(b.ok(&anna, done_by("anna", "a1!e", 1, NOW)), (1, 0));
    let own = effective(&anna, &b.world, &org(), &aktion(), NOW);
    assert!(own.grants.iter().any(|g| g.has(Capability::Mark) && g.scope.depth() == 2 && g.role == fm_rights::Role::Helper), "as a Helper: {own:?}");
    b.ok(&anna, release("a1"));
    assert_eq!(too_late(&mut b, &anna, done_by("anna", "a1!e", 2, NOW + 1)), Reason::RunEnded);
    // given to a Gruppe: its people collect there, and the others stay out
    let given = collected_by(area("a2", Art::Austeilen, Some("sued"), None, square(1, 0), 1), "sued");
    b.ok(&admin(), given);
    assert_eq!(b.ok(&ben(), collect("s2", "a2")), (1, 0));
    assert!(matches!(b.no(&anna, collect("s3", "a2")), Reason::Forbidden { .. } | Reason::NotFree));
    assert_eq!(b.no(&helper("hugo"), collect("s3", "a2")), Reason::NotFree);
}

/// Two phones took the same Gebiet over without a network. Both were out: they end up in one Lauf, with their own times.
#[test]
fn two_who_took_it_over_without_a_network_are_together() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    b.now = NOW + 60 * MIN;
    b.ok(&heidi, collect_at("s2", "h1", 1, NOW + 10 * MIN));
    b.ok(&hugo, collect_at("s1", "h1", 2, NOW + 5 * MIN));
    assert_eq!((at_it(&b, "s2").len(), lauf(&b, "s2").persons, b.world.laeufe.len()), (2, 3, 1));
    b.ok(&hugo, marks("h1", vec![in_lauf("s1", mark(house(1), Status::Completed, stamp(NOW + 20 * MIN, "hugo")))]));
    assert_eq!(lauf(&b, "s2").houses, 1);
}

#[test]
fn the_ones_who_collect_along_pause_it_and_say_how_many_they_are() {
    let mut b = Bench::furnished();
    let hugo = helper("hugo");
    b.ok(&hugo, collect("s1", "h1"));
    let change = |persons, join, paused| Body::RunUpdate { id: LaufId::new("s1"), persons, join, paused, at: None };
    assert_eq!(b.ok(&hugo, change(Some(4), None, None)), (1, 0));
    b.now += MIN;
    assert_eq!(b.ok(&hugo, change(None, None, Some(true))), (1, 0));
    assert_eq!(b.no(&hugo, change(None, Some(Join::Privat), None)), forbidden(Why::MissingCapability), "nobody shuts the others out");
    assert_eq!(b.no(&helper("heidi"), change(None, None, Some(false))), forbidden(Why::MissingCapability), "she is not at it");
    b.now += 100 * MIN;
    assert_eq!(lauf(&b, "s1").time(b.now).ran, MIN);
}

#[test]
fn a_pause_set_by_the_clock_of_the_lauf_moves_everybody() {
    let mut b = Bench::furnished();
    b.ok(&helper("hugo"), collect("s1", "h1"));
    b.now += 60 * MIN;
    b.ok(&helper("hugo"), release("h1"));
    // it was over earlier than he said: nobody was at it for longer than it ran
    let seen = lauf(&b, "s1").changes().to_vec();
    b.ok(&admin(), Body::RunCorrect { id: LaufId::new("s1"), seen: seen.clone(), uhr: seen, ended_at: Some(NOW + 30 * MIN) });
    assert_eq!(lauf(&b, "s1").mit[0].bis, Some(NOW + 30 * MIN));
}

/// Until version 9 the Gebiet itself said who held it, and the log had words for it. A world, an entry and a command of then are still read.
#[test]
fn what_was_stored_before_is_still_read() {
    let ring = "[[13.0,51.0],[13.01,51.0],[13.01,51.01],[13.0,51.0]]";
    let world = format!(
        r#"{{"gruppen":{{}},"gebiete":{{"h1":{{"value":{{"id":"h1","art":"abholen","name":"H","ring":{ring},"rev":1,"collected":{{"by":"hugo","at":5}}}},"deleted":false}}}},"laeufe":{{}}}}"#
    );
    let mut world: World = serde_json::from_str(&world).expect("a world as it was stored");
    assert_eq!(world.sammelstand(world.gebiet(&gebiet("h1")).expect("h1")), Some(Sammelstand::Frei), "who held it takes it over again");
    let before = world.clone();
    for old in [r#"{"t":"collected","gebiet":"h1","by":"hugo","at":77}"#, r#"{"t":"released","gebiet":"h1"}"#] {
        world.apply(&serde_json::from_str::<Event>(old).expect("an entry of the log"));
    }
    assert_eq!(world, before);
    let old: Body = serde_json::from_str(r#"{"t":"collect","gebiet":"h1"}"#).expect("a command a phone kept");
    assert_eq!(Bench::furnished().no(&helper("hugo"), old), Reason::BadId);
    assert!(matches!(serde_json::from_str(r#"{"t":"release","gebiet":"h1"}"#), Ok(Body::Release { at: None, .. })));
}
