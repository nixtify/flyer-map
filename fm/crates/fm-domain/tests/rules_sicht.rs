//! Who sees a Lauf while it is under way, and is in it: whoever was let in, the Gruppe, or the people of all Gruppen. Once it has ended it is everybody's.
mod support;

use fm_domain::{judge::may_join, Body, Caller, Ctx, Event, Join, LaufId, LaufIn, Reason, Status, Why};
use fm_rights::{Grant, Role, Scope};
use support::*;

fn id() -> LaufId {
    LaufId::new("l1")
}
fn open_for(join: Join) -> Bench {
    let mut b = Bench::furnished();
    b.ok(&anna(), Body::RunStart { run: LaufIn { id: id(), blatt: blatt("a1"), persons: 2, join, sonder: false, at: None } });
    b
}
fn open_to(join: Join) -> Body {
    Body::RunUpdate { id: id(), persons: None, join: Some(join), paused: None, at: None }
}
fn end() -> Body {
    Body::RunEnd { id: id(), at: None }
}
fn with<T>(b: &Bench, who: &Caller, ask: impl Fn(&Ctx) -> T) -> T {
    ask(&Ctx::new(&b.frame.org, &b.frame.aktion, who, &b.world, b.now, &b.frame.limits))
}
/// Whether the person sees the Lauf, and may be in it.
fn there(b: &Bench, who: &Caller) -> (bool, bool) {
    with(b, who, |cx| (cx.sees_lauf(&b.world, &b.world.laeufe[&id()]), may_join(&b.world, cx, &id()).is_ok()))
}
fn house_in(n: usize, wall: u64, who: &Caller) -> Body {
    marks("a1", vec![in_lauf("l1", mark(house(n), Status::Completed, stamp(wall, &who.principal)))])
}

#[test]
fn a_private_lauf_is_there_for_who_was_let_in_and_who_runs_the_aktion() {
    let mut b = open_for(Join::Privat);
    let gast = guest("gast", &["l1"]);
    for (who, sees) in [(anna(), true), (admin(), true), (gast, true), (lead(), false), (ben(), false), (viewer(), false)] {
        assert_eq!(there(&b, &who).0, sees, "{}", who.principal);
        assert_eq!(there(&b, &who).1, sees, "{}", who.principal);
    }
    // to the others it is not there, whatever they ask
    for body in [end(), open_to(Join::Team), Body::RunEstimate { id: id(), ran: 1 }, Body::RunResume { id: id(), at: None }] {
        assert_eq!(b.no(&lead(), body), Reason::NotFound);
    }
    b.ok(&lead(), house_in(1, NOW, &lead()));
    assert_eq!(b.world.laeufe[&id()].houses, 0, "a mark of theirs is none of it");
    // what is told of it goes to nobody else either
    let start = Event::LaufSet { lauf: b.world.laeufe[&id()].clone(), moved: true };
    assert!(with(&b, &anna(), |cx| cx.sees(&b.world, &start)) && with(&b, &lead(), |cx| !cx.sees(&b.world, &start) && !cx.loses(&b.world, &start)));
    b.ok(&anna(), end());
    assert!(there(&b, &lead()).0 && there(&b, &ben()).0, "it is part of how far the Aktion is");
}

/// The guest of another Lauf in the same Gebiet reads the sheet, and with it the Läufe that ended there. When one goes on it is private again.
#[test]
fn whoever_saw_a_private_lauf_when_it_had_ended_loses_it_when_it_goes_on() {
    let mut b = open_for(Join::Privat);
    b.ok(&anna(), run_start("l2", "a1"));
    b.ok(&anna(), end());
    let gast = guest("gast", &["l2"]);
    assert!(there(&b, &gast).0);
    let on = b.run(&anna(), Body::RunResume { id: id(), at: None }).events;
    let loses = |who: &Caller| with(&b, who, |cx| on.iter().any(|e| cx.loses(&b.world, e) && !cx.sees(&b.world, e)));
    assert!(!there(&b, &gast).0 && loses(&gast), "what the device holds of it must go: {on:?}");
    assert!(loses(&lead()) && !loses(&anna()) && !loses(&guest("fern", &["l9"])));
}

#[test]
fn a_lauf_of_the_gruppe_is_everybodys_once_it_has_ended() {
    let mut b = open_for(Join::Team);
    assert_eq!((there(&b, &lead()), there(&b, &ben()), there(&b, &viewer())), ((true, true), (false, false), (true, false)));
    b.ok(&anna(), end());
    assert_eq!(b.no(&ben(), house_in(1, NOW, &ben())), forbidden(Why::OutOfScope), "they were not in it");
    let over = Event::LaufEnded { lauf: b.world.laeufe[&id()].clone() };
    assert!(!with(&b, &ben(), |cx| cx.comes_or_goes(&ben(), &b.world, &over)));
    assert!(there(&b, &ben()).0);
    assert!(!there(&b, &guest("gast", &["l9"])).0, "a guest of another Lauf does not know the Aktion");
    assert!(!there(&b, &helper("hugo")).0 || with(&b, &helper("hugo"), |cx| cx.knows(b.world.gebiet(&gebiet("a1")).expect("there"))));
}

/// Open to all: the other Gruppen work in this Gebiet, in this task, for as long as the Lauf is under way.
#[test]
fn a_lauf_open_to_all_lets_the_other_gruppen_work_there() {
    let mut b = open_for(Join::Team);
    let before = forbidden(Why::OutOfScope);
    assert_eq!(b.no(&ben(), house_in(1, NOW, &ben())), before);
    assert!(b.run(&anna(), open_to(Join::Alle)).rights_moved);
    assert_eq!(there(&b, &ben()), (true, true));
    b.ok(&ben(), house_in(1, NOW, &ben()));
    assert_eq!(b.world.laeufe[&id()].houses, 1);
    assert!(matches!(b.no(&ben(), end()), Reason::Forbidden { .. }), "it is not theirs to end");
    assert!(matches!(b.no(&ben(), one("a1!e", 1, Status::Completed, NOW, "ben")), Reason::Forbidden { .. } | Reason::NotFound), "nor the other task");
    // who only looks, who only collects and who belongs to another Aktion gain nothing
    for who in [viewer(), helper("hugo"), stranger(), guest("gast", &["l9"])] {
        assert!(!there(&b, &who).1, "{}", who.principal);
    }
    let mut short = ben();
    short.access.grants[0].minus.push(fm_rights::Capability::Annotate);
    let may = |who: &Caller| with(&b, who, |cx| cx.may_in(fm_domain::Action::Annotate, b.world.gebiet(&gebiet("a1")).expect("there"), &blatt("a1")));
    assert!(may(&ben()) && !may(&short), "nothing they lack at home");
    let mut looks = ben();
    looks.access.grants[0].minus.push(fm_rights::Capability::Mark);
    assert_eq!(there(&b, &looks), (false, false), "who does not work at home does not look here either");
    assert!(b.run(&anna(), end()).rights_moved);
    // what they did until then still counts, like with every guest
    b.ok(&ben(), house_in(2, NOW, &ben()));
    assert_eq!(b.world.laeufe[&id()].houses, 2);
    b.now = NOW + 60_000;
    b.run(&ben(), house_in(3, NOW + 1, &ben()));
    assert_eq!(b.world.laeufe[&id()].houses, 2, "nothing done later");
    assert_eq!(b.no(&looks, house_in(3, NOW, &looks)), before);
    b.now = NOW + fm_domain::LATE_MS + 1;
    assert_eq!(b.no(&ben(), house_in(3, NOW, &ben())), before);
}

/// Whoever is there anyway has nothing to start over for, and nor has who gains nothing by it.
#[test]
fn only_who_is_let_in_from_elsewhere_comes_and_goes() {
    let b = open_for(Join::Alle);
    let event = Event::LaufEnded { lauf: b.world.laeufe[&id()].clone() };
    for (who, moves) in
        [(ben(), true), (guest("gast", &["l1"]), true), (anna(), false), (lead(), false), (admin(), false), (viewer(), false), (helper("hugo"), false)]
    {
        assert_eq!(with(&b, &who, |cx| cx.comes_or_goes(&who, &b.world, &event)), moves, "{}", who.principal);
    }
}

/// Whoever only distributes, in one Gebiet, is not brought to collect in another.
#[test]
fn a_lauf_open_to_all_is_for_those_who_work_in_its_task() {
    let mut b = Bench::furnished();
    b.ok(&admin(), collected_by(area("a1", fm_domain::Art::Austeilen, Some("nord"), None, square(0, 0), 1), "nord"));
    b.ok(&anna(), Body::RunStart { run: LaufIn { id: id(), blatt: blatt("a1!e"), persons: 2, join: Join::Alle, sonder: false, at: None } });
    let mut one = ben();
    one.access.grants = vec![Grant::new(Role::Member, Scope::Gebiet { org: org(), aktion: aktion(), gebiet: gebiet("a2") })];
    assert_eq!((there(&b, &ben()).1, there(&b, &one).1), (true, false));
    // ended, it is no more to a guest of the other task
    b.ok(&lead(), run_start("l9", "a1"));
    b.ok(&anna(), end());
    assert_eq!((there(&b, &guest("gast", &["l9"])).0, there(&b, &one).0), (false, true));
}

/// As they were stored and sent before: "nur ich" and "mit Link".
#[test]
fn the_words_of_before_are_understood() {
    let read = |word: &str| serde_json::from_str::<Join>(word).expect("a word of before");
    assert_eq!((read("\"closed\""), read("\"link\""), read("\"team\"")), (Join::Privat, Join::Team, Join::Team));
}
