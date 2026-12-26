//! Collecting in a Gebiet together: anybody takes it over or joins, nobody has to let them in, and it is free when the last has left.
mod support;

use fm_domain::{effective, Art, Body, CollectIn, Counts, Ctx, Event, Join, Lauf, LaufId, LaufStatus, Reason, Sammelstand, Status, Verdict, Why, World};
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

/// How many Läufe the sheet has had.
fn in_sheet(b: &Bench, g: &str) -> usize {
    b.world.laeufe.values().filter(|l| l.blatt == blatt(g)).count()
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
    assert!(
        matches!(&joined.events[..], [Event::LaufSet { moved: false, .. }]) && joined.rights_moved,
        "nobody else comes in, but she reads the notes now: {joined:?}"
    );
    assert_eq!((at_it(&b, "s1"), lauf(&b, "s1").persons, in_sheet(&b, "h1")), (vec!["hugo".into(), "heidi".into()], 3, 1), "one Lauf, not two");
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
    b.now += 23 * 60 * MIN - 1;
    b.ok(&hugo, done_by("hugo", "h1", 2, NOW + 55 * MIN));
    b.now += 2;
    assert_eq!(b.no(&hugo, done_by("hugo", "h1", 3, NOW + 55 * MIN)), forbidden(Why::MissingCapability), "a day, not longer");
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

/// Anna may only look where her Gruppe collects. She is out along with them, and knows of no Gebiet she did not know of before.
#[test]
fn collecting_along_shows_no_other_gebiet() {
    let mut b = Bench::furnished();
    let mut anna = anna();
    anna.access.grants[0].minus.push(Capability::Mark);
    b.ok(&admin(), collected_by(area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), 1), "nord"));
    let known = |b: &Bench| {
        let cx = Ctx::new(&b.frame.org, &b.frame.aktion, &anna, &b.world, b.now, &b.frame.limits);
        b.world.gebiete.keys().filter(|id| cx.visible(&b.world, id).is_ok()).cloned().collect::<Vec<_>>()
    };
    let before = known(&b);
    assert!(before.contains(&gebiet("a1")) && !before.contains(&gebiet("h1")));
    assert_eq!(b.ok(&anna, collect("s1", "a1")), (1, 0));
    assert_eq!(known(&b), before);
}

/// Two phones took the same Gebiet over without a network. Both were out: they end up in one Lauf, with their own times.
#[test]
fn two_who_took_it_over_without_a_network_are_together() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    b.now = NOW + 60 * MIN;
    b.ok(&heidi, collect_at("s2", "h1", 1, NOW + 10 * MIN));
    b.ok(&hugo, collect_at("s1", "h1", 2, NOW + 5 * MIN));
    assert_eq!((at_it(&b, "s2").len(), lauf(&b, "s2").persons, in_sheet(&b, "h1")), (2, 3, 1));
    let uhr: Vec<_> = lauf(&b, "s2").changes().iter().map(|c| (c.at, c.persons)).collect();
    assert_eq!(uhr, [(NOW + 5 * MIN, 2), (NOW + 10 * MIN, 3)], "each from when they were there");
    // also what he did before the other began
    b.ok(&hugo, marks("h1", vec![in_lauf("s1", mark(house(1), Status::Completed, stamp(NOW + 7 * MIN, "hugo")))]));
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
    let mut log = |line: &str| world.apply(&serde_json::from_str::<Event>(line).expect("an entry of the log"));
    log(r#"{"t":"released","gebiet":"h1"}"#);
    log(r#"{"t":"collected","gebiet":"h1","by":"heidi","at":77}"#);
    assert!(world.bring_up_to_date() && !world.bring_up_to_date(), "once is enough");
    assert_eq!(world.sammelstand(world.gebiet(&gebiet("h1")).expect("h1")), Some(Sammelstand::Uebernommen));
    let held = world.sammelt("heidi").expect("she is at it, as she was");
    assert_eq!((held.started_at, held.time(NOW).ran, world.sammelt("hugo")), (77, 0, None), "and no time is made up for her");
    let old: Body = serde_json::from_str(r#"{"t":"collect","gebiet":"h1"}"#).expect("a command a phone kept");
    let mut b = Bench::furnished();
    b.ok(&helper("hugo"), old);
    b.ok(&helper("hugo"), done_by("hugo", "h1", 1, NOW));
    assert_eq!(b.world.sammelt("hugo").map(|l| l.houses), Some(1), "he took it over, and what he did in it counts");
    assert!(matches!(serde_json::from_str(r#"{"t":"release","gebiet":"h1"}"#), Ok(Body::Release { at: None, .. })));
}

fn leave_at(g: &str, at: u64) -> Body {
    Body::Release { gebiet: gebiet(g), at: Some(at) }
}
fn one_in(lauf: &str, g: &str, n: usize, wall: u64) -> Body {
    marks(g, vec![in_lauf(lauf, mark(house(n), Status::Completed, stamp(wall, "x")))])
}
fn uhr(b: &Bench, id: &str) -> Vec<(u64, u16)> {
    lauf(b, id).changes().iter().map(|c| ((c.at - NOW) / MIN, c.persons)).collect()
}

/// Whoever comes or goes changes the number from then on, by as many as they are, whenever the server hears of it.
#[test]
fn coming_and_going_heard_of_late_counts_from_when_it_was() {
    let (hugo, heidi, fred) = (helper("hugo"), helper("heidi"), helper("fred"));
    let mut b = Bench::furnished();
    b.now = NOW + 90 * MIN;
    b.ok(&hugo, collect_at("s1", "h1", 1, NOW));
    b.ok(&fred, collect_at("s1", "h1", 2, NOW + 60 * MIN));
    b.ok(&heidi, collect_at("s1", "h1", 1, NOW + 30 * MIN));
    assert_eq!(uhr(&b, "s1"), [(0, 1), (30, 2), (60, 4)]);
    b.ok(&hugo, leave_at("h1", NOW + 40 * MIN));
    assert_eq!((uhr(&b, "s1"), lauf(&b, "s1").persons), (vec![(0, 1), (30, 2), (40, 1), (60, 3)], 3));
    // fred goes, and heidi, who is heard of last, had gone before him
    b.ok(&fred, leave_at("h1", NOW + 80 * MIN));
    b.ok(&heidi, leave_at("h1", NOW + 70 * MIN));
    let over = lauf(&b, "s1");
    let until = |who: &str| over.mit.iter().find(|m| m.wer == who).and_then(|m| m.bis).map(|bis| (bis - NOW) / MIN);
    assert_eq!((until("heidi"), until("fred"), over.ended_at), (Some(70), Some(80), Some(NOW + 80 * MIN)));
    assert_eq!(uhr(&b, "s1")[3..], [(60, 3), (70, 2), (80, 0)]);
}

/// The Leitung says it was over earlier than somebody left who came with nobody, so that only the list of those at it knows of them.
#[test]
fn it_ends_no_earlier_than_the_last_who_left() {
    let mut b = Bench::furnished();
    b.now = NOW + 60 * MIN;
    b.ok(&admin(), collect_at("s1", "h1", 1, NOW));
    b.ok(&helper("hugo"), collect_at("s1", "h1", 1, NOW + 10 * MIN));
    let paused = |paused, at| Body::RunUpdate { id: LaufId::new("s1"), persons: None, join: None, paused: Some(paused), at: Some(NOW + at * MIN) };
    b.ok(&admin(), paused(true, 15));
    b.ok(&helper("hugo"), leave_at("h1", NOW + 40 * MIN));
    b.ok(&admin(), Body::RunEnd { id: LaufId::new("s1"), at: Some(NOW + 20 * MIN) });
    assert_eq!(lauf(&b, "s1").ended_at, Some(NOW + 40 * MIN));
}

/// However many somebody says they are, they take their own with them, and the others stay.
#[test]
fn whoever_leaves_takes_the_people_they_counted() {
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    let all = |persons| Body::RunUpdate { id: LaufId::new("s1"), persons: Some(persons), join: None, paused: None, at: None };
    for (came, then) in [(1, 4), (3, 1)] {
        let mut b = Bench::furnished();
        b.ok(&hugo, collect_at("s1", "h1", came, NOW));
        b.now += MIN;
        b.ok(&hugo, all(then));
        b.now += MIN;
        b.ok(&heidi, collect("s1", "h1"));
        assert_eq!(lauf(&b, "s1").persons, then + 1);
        b.now += MIN;
        assert_eq!(b.no(&admin(), all(9)), Reason::NotCollected, "how many they are is theirs to say");
        b.ok(&hugo, release("h1"));
        assert_eq!(lauf(&b, "s1").persons, 1, "heidi alone");
    }
}

/// His phone had no network when he counted more people. Whoever came since is not among them.
#[test]
fn people_counted_without_a_network_are_added_to_those_who_came() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    b.ok(&hugo, collect("s1", "h1"));
    b.now = NOW + 30 * MIN;
    b.ok(&heidi, collect_at("s1", "h1", 3, NOW + 20 * MIN));
    for (persons, at) in [(2, 10), (3, 11), (4, 12)] {
        b.ok(&hugo, Body::RunUpdate { id: LaufId::new("s1"), persons: Some(persons), join: None, paused: None, at: Some(NOW + at * MIN) });
    }
    assert_eq!(uhr(&b, "s1"), [(0, 1), (10, 2), (11, 3), (12, 4), (20, 7)]);
    b.ok(&hugo, release("h1"));
    assert_eq!(lauf(&b, "s1").persons, 3, "heidi and her two");
}

/// He left before it was said to be done, and is heard of after: he had not stayed, and does not come back with it.
#[test]
fn leaving_is_heard_of_after_the_end() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    b.ok(&hugo, collect("s1", "h1"));
    b.ok(&heidi, collect("s1", "h1"));
    b.now = NOW + 60 * MIN;
    b.ok(&heidi, fertig("h1", true));
    b.now = NOW + 70 * MIN;
    assert_eq!(b.no(&hugo, leave_at("h1", NOW + 65 * MIN)), Reason::NotCollected, "it was over by then");
    b.ok(&hugo, leave_at("h1", NOW + 30 * MIN));
    assert_eq!((uhr(&b, "s1"), lauf(&b, "s1").ended_at), (vec![(0, 2), (30, 1)], Some(NOW + 60 * MIN)));
    b.ok(&heidi, fertig("h1", false));
    assert!(lauf(&b, "s1").is_dabei("heidi") && !lauf(&b, "s1").is_dabei("hugo"));
    b.ok(&hugo, collect("s2", "h2"));
}

/// Coming back counts from after one left, whatever the phone says.
#[test]
fn nobody_comes_back_before_they_left() {
    let mut b = Bench::furnished();
    let hugo = helper("hugo");
    b.ok(&hugo, collect("s1", "h1"));
    b.ok(&helper("heidi"), collect("s1", "h1"));
    b.now = NOW + 60 * MIN;
    b.ok(&hugo, leave_at("h1", NOW + 30 * MIN));
    b.ok(&hugo, collect_at("s1", "h1", 1, NOW + 10 * MIN));
    assert_eq!(uhr(&b, "s1"), [(0, 2)], "back at the moment he left, not twice from before it");
}

/// He saw the Gebiet by another right than the one he collects by. Without that he sees nothing there, though he is still named.
#[test]
fn whoever_may_not_look_any_more_does_not_work_there() {
    let mut b = Bench::furnished();
    let mut both = anna();
    both.access.grants.extend(viewer().access.grants);
    b.ok(&both, collect("s1", "a1"));
    b.ok(&both, done_by("anna", "a1!e", 1, NOW));
    assert!(matches!(b.no(&anna(), done_by("anna", "a1!e", 2, NOW + 1)), Reason::Forbidden { .. }));
}

/// Being at it lets nobody do more than their right does: whoever only looks from now on neither changes the Lauf nor ends it for the others.
#[test]
fn whoever_lost_the_right_is_at_it_in_name_only() {
    let mut b = Bench::furnished();
    let mut hugo = helper("hugo");
    b.ok(&hugo, collect("s1", "h1"));
    b.ok(&helper("heidi"), collect("s1", "h1"));
    hugo.access = viewer().access;
    let pause = Body::RunUpdate { id: LaufId::new("s1"), persons: None, join: None, paused: Some(true), at: None };
    assert_eq!(b.no(&hugo, pause), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&hugo, fertig("h1", true)), forbidden(Why::MissingCapability));
    b.ok(&helper("heidi"), fertig("h1", true));
    assert_eq!(b.no(&hugo, fertig("h1", false)), forbidden(Why::MissingCapability), "nor what he was at until then");
}

/// Whom marking was taken from can be at it where their Gruppe collects, but that shows them nothing more: no outline of what is left to the Helpers.
#[test]
fn collecting_along_without_the_right_to_mark_shows_nothing_new() {
    let mut b = Bench::furnished();
    b.ok(&admin(), collected_by(area("a2", Art::Austeilen, Some("sued"), None, square(1, 0), 1), "sued"));
    let mut looks = ben();
    looks.access.grants[0].minus.push(Capability::Mark);
    for who in [ben(), looks] {
        let knows = |b: &Bench| {
            let cx = fm_domain::Ctx::new(&b.frame.org, &b.frame.aktion, &who, &b.world, b.now, &b.frame.limits);
            b.world.gebiete.values().filter(|h| cx.knows(&h.value)).map(|h| h.value.id.to_string()).collect::<Vec<_>>()
        };
        let before = knows(&b);
        b.ok(&who, collect("s1", "a2"));
        assert_eq!((knows(&b), at_it(&b, "s1")), (before, vec!["ben".to_string()]));
        b.ok(&who, release("a2"));
        b.world.laeufe.remove(&LaufId::new("s1"));
    }
}

/// What is collected after the Lauf was over is marked all the same, but was not done in it.
#[test]
fn a_mark_after_the_end_counts_for_no_lauf() {
    let mut b = Bench::furnished();
    b.ok(&admin(), collected_by(area("a2", Art::Austeilen, Some("sued"), None, square(1, 0), 1), "sued"));
    b.ok(&ben(), collect("s1", "a2"));
    b.ok(&admin(), Body::RunEnd { id: LaufId::new("s1"), at: None });
    for (n, at, houses) in [(1, b.now, 1), (2, b.now + 1, 1)] {
        b.now = at;
        let body = Body::Marks { blatt: blatt("a2!e"), marks: vec![in_lauf("s1", mark(house(n), Status::Completed, stamp(at, "ben")))] };
        assert_eq!((b.ok(&ben(), body), lauf(&b, "s1").houses), ((1, 0), houses));
    }
}

/// A Lauf shut to others keeps those who are in it.
#[test]
fn whoever_is_at_it_stays_when_it_is_made_private() {
    let mut b = Bench::furnished();
    b.ok(&admin(), collected_by(area("a2", Art::Austeilen, Some("sued"), None, square(1, 0), 1), "sued"));
    let mut udo = ben();
    udo.principal = "udo".into();
    b.ok(&ben(), collect("s1", "a2"));
    b.ok(&udo, collect("s2", "a2"));
    b.ok(&ben(), Body::RunUpdate { id: LaufId::new("s1"), persons: None, join: Some(Join::Privat), paused: None, at: None });
    let sees = |who: &fm_domain::Caller, b: &Bench| {
        let (org, aktion, limits) = (org(), aktion(), fm_domain::Limits::default());
        fm_domain::Ctx::new(&org, &aktion, who, &b.world, b.now, &limits).sees_lauf(&b.world, &lauf(b, "s1"))
    };
    assert!(sees(&udo, &b) && !sees(&lead(), &b));
    // what he did in it counts for it, also when it is over before he is heard of
    let late = one_in("s1", "a2!e", 1, NOW + MIN);
    b.now = NOW + 2 * MIN;
    b.ok(&ben(), Body::RunEnd { id: LaufId::new("s1"), at: None });
    b.ok(&udo, late);
    assert_eq!(lauf(&b, "s1").houses, 1);
}
