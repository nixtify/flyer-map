//! "Gebiet fertig": said of the whole, without a single house marked, and taken back so that everything is as it was.
mod support;

use fm_domain::{Body, FertigIn, Key, Lauf, LaufId, LaufStatus, Reason, Sammelstand, Status, Why};
use support::*;

const MIN: u64 = 60_000;

fn lauf(b: &Bench, id: &str) -> Lauf {
    b.world.laeufe[&LaufId::new(id)].clone()
}
fn stand(b: &Bench, g: &str) -> Option<Sammelstand> {
    b.world.sammelstand(b.world.gebiet(&gebiet(g)).expect("a Gebiet"))
}

#[test]
fn whoever_collects_says_it_and_the_lauf_is_over_without_a_house_marked() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    b.ok(&hugo, collect("s1", "h1"));
    b.ok(&heidi, collect("s2", "h1"));
    assert_eq!(b.no(&helper("fred"), fertig("h1", true)), forbidden(Why::MissingCapability), "not at it, and does not run things");
    b.now += 30 * MIN;
    assert!(b.run(&hugo, fertig("h1", true)).rights_moved);
    assert_eq!((stand(&b, "h1"), lauf(&b, "s1").status, b.sheets.contains_key(&blatt("h1"))), (Some(Sammelstand::Fertig), LaufStatus::Ended, false));
    assert_eq!(b.ok(&hugo, fertig("h1", true)), (0, 1), "said twice is said once");
    assert_eq!(b.ok(&heidi, fertig("h1", true)), (0, 1), "nor do two who were out together quarrel about it");
    assert_eq!(b.no(&helper("fred"), collect("s3", "h1")), Reason::GebietFertig);
    assert_eq!(b.no(&admin(), Body::RunResume { id: LaufId::new("s1"), at: None }), Reason::GebietFertig, "that is taken back first");
}

#[test]
fn taken_back_everything_is_as_it_was() {
    let mut b = Bench::furnished();
    let (hugo, heidi, fred) = (helper("hugo"), helper("heidi"), helper("fred"));
    b.ok(&hugo, collect("s1", "h1"));
    b.ok(&fred, collect("s1", "h1"));
    b.ok(&heidi, collect("s2", "h1"));
    b.ok(&hugo, one("h1", 1, Status::Later, NOW, "hugo"));
    b.now += 5 * MIN;
    b.ok(&fred, release("h1"));
    let before = (b.sheets.clone(), lauf(&b, "s1").persons);
    b.now += 25 * MIN;
    b.ok(&heidi, fertig("h1", true));
    b.now += MIN;
    assert_eq!(b.no(&fred, fertig("h1", false)), forbidden(Why::MissingCapability), "he had left before");
    b.ok(&hugo, fertig("h1", false));
    let again = lauf(&b, "s1");
    assert_eq!((stand(&b, "h1"), again.dabei().map(|m| m.wer.as_str()).collect::<Vec<_>>()), (Some(Sammelstand::Uebernommen), vec!["hugo", "heidi"]));
    assert_eq!((b.sheets.clone(), again.persons), before);
    assert_eq!(again.time(b.now).ran, 30 * MIN, "the minute in between was no work");
    b.ok(&heidi, one("h1", 2, Status::Completed, b.now, "heidi"));
}

#[test]
fn whoever_went_on_elsewhere_stays_there_when_it_is_taken_back() {
    let mut b = Bench::furnished();
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    b.ok(&hugo, collect("s1", "h1"));
    b.ok(&heidi, collect("s1", "h1"));
    b.ok(&hugo, fertig("h1", true));
    b.ok(&hugo, collect("s2", "h2"));
    b.ok(&heidi, fertig("h1", false));
    assert!(lauf(&b, "s1").is_dabei("heidi") && !lauf(&b, "s1").is_dabei("hugo") && lauf(&b, "s2").is_dabei("hugo"));
    assert_eq!(lauf(&b, "s1").persons, 1, "and his people with him");
    // the last one too has gone on: then nobody is at it, and it is free
    b.ok(&heidi, fertig("h1", true));
    b.ok(&heidi, collect("s2", "h2"));
    b.ok(&admin(), fertig("h1", false));
    assert_eq!((stand(&b, "h1"), lauf(&b, "s1").status), (Some(Sammelstand::Frei), LaufStatus::Ended));
}

#[test]
fn a_free_gebiet_is_said_to_be_done_by_who_runs_things_there_with_a_guess_of_the_time() {
    let mut b = Bench::furnished();
    let say = |g: &str, geschaetzt: u64| Body::Fertig(FertigIn { blatt: blatt(g), fertig: true, at: None, geschaetzt });
    assert_eq!(b.no(&helper("hugo"), say("h1", 0)), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&admin(), say("h1", 25 * 60 * MIN)), Reason::BadValue);
    assert_eq!(b.no(&admin(), say("h", 0)), Reason::NotLeaf);
    b.ok(&admin(), say("h1", 40 * MIN));
    let held = &b.world.fertig[&blatt("h1")];
    assert_eq!((held.geschaetzt, held.laeufe.len()), (40 * MIN, 0));
    // each task on its own: distributed is not collected
    b.ok(&anna(), say("a1", 0));
    assert_eq!((stand(&b, "a1"), b.world.fertig.contains_key(&blatt("a1"))), (Some(Sammelstand::Frei), true));
    assert_eq!(b.no(&anna(), say("a2", 0)), forbidden(Why::OutOfScope), "another Gruppe's");
    b.ok(&anna(), fertig("a1", false));
    assert_eq!(b.ok(&anna(), fertig("a1", false)), (0, 1));
}

/// A phone without a network was out before somebody said it was done: what they did counts, and nothing runs again.
#[test]
fn a_lauf_from_before_arrives_ended() {
    let mut b = Bench::furnished();
    b.now = NOW + 60 * MIN;
    b.ok(&lead(), fertig("a1", true));
    b.now += 30 * MIN;
    let Body::RunStart { mut run } = run_start("l1", "a1") else { unreachable!() };
    run.at = Some(NOW + 10 * MIN);
    b.ok(&anna(), Body::RunStart { run });
    assert_eq!((lauf(&b, "l1").status, lauf(&b, "l1").ended_at), (LaufStatus::Ended, Some(NOW + 60 * MIN)));
    b.ok(&anna(), marks("a1", vec![in_lauf("l1", mark(Key::house("w1"), Status::Completed, stamp(NOW + 20 * MIN, "anna")))]));
    assert_eq!(lauf(&b, "l1").houses, 1);
    assert_eq!(b.no(&anna(), run_start("l2", "a1")), Reason::GebietFertig);
}

#[test]
fn a_gebiet_that_is_deleted_is_not_done_any_more() {
    let mut b = Bench::furnished();
    b.ok(&admin(), fertig("h1", true));
    b.ok(&admin(), Body::GebietRemove { id: gebiet("h1"), base_rev: 1 });
    assert!(b.world.fertig.is_empty());
}

fn say_at(g: &str, fertig: bool, at: u64) -> Body {
    Body::Fertig(FertigIn { blatt: blatt(g), fertig, at: Some(at), geschaetzt: 0 })
}

#[test]
fn it_counts_from_when_it_was_said_and_taken_back_not_from_when_it_was_heard() {
    let mut b = Bench::furnished();
    let hugo = helper("hugo");
    b.ok(&hugo, collect("s1", "h1"));
    b.now = NOW + 120 * MIN;
    b.ok(&hugo, say_at("h1", true, NOW + 10 * MIN));
    assert_eq!((b.world.fertig[&blatt("h1")].at, lauf(&b, "s1").ended_at), (NOW + 10 * MIN, Some(NOW + 10 * MIN)));
    b.ok(&hugo, say_at("h1", false, NOW + 11 * MIN));
    assert_eq!(lauf(&b, "s1").time(b.now).ran, 119 * MIN);
    // somebody without a network had said it before that: it was taken back since
    b.ok(&helper("heidi"), collect("s1", "h1"));
    assert_eq!(b.ok(&helper("heidi"), say_at("h1", true, NOW + 5 * MIN)), (0, 1));
    assert_eq!(stand(&b, "h1"), Some(Sammelstand::Uebernommen));
}

#[test]
fn whoever_had_left_does_not_come_back_with_it() {
    let mut b = Bench::furnished();
    let (hugo, fred) = (helper("hugo"), helper("fred"));
    b.ok(&hugo, collect("s1", "h1"));
    b.ok(&fred, collect("s1", "h1"));
    b.now = NOW + 5 * MIN;
    b.ok(&fred, release("h1"));
    b.now = NOW + 8 * MIN;
    // (it ends when fred left: later than hugo said, and at the very moment fred went)
    b.ok(&hugo, say_at("h1", true, NOW + 3 * MIN));
    b.ok(&hugo, fertig("h1", false));
    assert!(lauf(&b, "s1").is_dabei("hugo") && !lauf(&b, "s1").is_dabei("fred"));
    b.ok(&fred, collect("s2", "h2"));
}

#[test]
fn whoever_runs_the_aktion_takes_it_back_while_at_it_in_two() {
    let mut b = Bench::furnished();
    b.ok(&admin(), collect("s1", "h1"));
    b.ok(&admin(), collect("s2", "h2"));
    b.ok(&admin(), fertig("h1", true));
    b.ok(&admin(), fertig("h1", false));
    assert_eq!((stand(&b, "h1"), stand(&b, "h2")), (Some(Sammelstand::Uebernommen), Some(Sammelstand::Uebernommen)));
}

/// Done, then given to a Gruppe: whoever collected there before does not come back into it.
#[test]
fn what_was_given_to_a_gruppe_since_is_theirs() {
    let mut b = Bench::furnished();
    let hugo = helper("hugo");
    b.ok(&hugo, collect("s1", "a1"));
    b.ok(&hugo, fertig("a1!e", true));
    b.ok(&admin(), collected_by(area("a1", fm_domain::Art::Austeilen, Some("nord"), None, square(0, 0), 1), "sued"));
    assert_eq!(b.no(&hugo, fertig("a1!e", false)), Reason::NotFree);
    b.ok(&admin(), fertig("a1!e", false));
    assert_eq!((stand(&b, "a1"), lauf(&b, "s1").status), (Some(Sammelstand::Frei), LaufStatus::Ended));
    assert_eq!(b.no(&admin(), Body::RunResume { id: LaufId::new("s1"), at: None }), Reason::NotFree);
}

#[test]
fn a_main_area_that_is_done_is_not_cut_up() {
    let mut b = Bench::furnished();
    b.ok(&admin(), area("n", fm_domain::Art::Abholen, None, None, square(3, 3), 0));
    b.ok(&admin(), fertig("n", true));
    let part = area("n1", fm_domain::Art::Abholen, None, Some("n"), inner(3, 3, 0), 0);
    assert_eq!(b.no(&admin(), part.clone()), Reason::GebietFertig);
    b.ok(&admin(), fertig("n", false));
    b.ok(&admin(), part);
}
