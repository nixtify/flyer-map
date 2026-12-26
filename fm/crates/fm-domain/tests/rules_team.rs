//! What the lead of a Gruppe lets its Members do: the switches, whom they reach and whom not.
mod support;

use fm_domain::{judge, Aufgabe, Body, Change, Ctx, GruppeIn, Join, LaufId, LaufIn, Reason, Status, Why};
use fm_rights::{Capability, Grant, Role, Scope};
use std::collections::BTreeMap;
use support::*;

/// The Gruppe with exactly these switches.
fn switch(b: &Bench, id: &str, schalter: &[(Capability, bool)]) -> Body {
    let held = &b.world.gruppen[&gruppe(id)].value;
    Body::Gruppe { gruppe: GruppeIn { schalter: Some(schalter.iter().copied().collect()), ..GruppeIn::of(held) } }
}
fn persons(n: u16) -> Body {
    Body::RunUpdate { id: LaufId::new("l1"), persons: Some(n), join: None, paused: None, at: None }
}
fn may_let_in(b: &Bench, who: &fm_domain::Caller) -> bool {
    let cx = Ctx::new(&b.frame.org, &b.frame.aktion, who, &b.world, b.now, &b.frame.limits);
    judge::guest(&b.world, &cx, &LaufId::new("l1")).is_ok()
}
const NOT_ALLOWED: Reason = Reason::Forbidden { why: Why::MissingCapability };

#[test]
fn the_lead_switches_what_the_members_may() {
    let mut b = Bench::furnished();
    b.ok(&lead(), run_start("l1", "a1"));
    b.ok(&anna(), one("a1", 1, Status::Completed, NOW, "anna"));
    b.ok(&anna(), persons(3));
    assert!(may_let_in(&b, &anna()));

    let off = switch(&b, "nord", &[(Capability::Mark, false)]);
    assert_eq!(b.no(&anna(), off.clone()), NOT_ALLOWED, "a Member switches nothing");
    assert!(b.run(&lead(), off).rights_moved, "whoever may no longer mark leaves the Lauf they were in");
    assert_eq!(b.no(&anna(), one("a1", 2, Status::Completed, NOW, "anna")), NOT_ALLOWED);
    b.ok(&anna(), persons(4));
    b.ok(&lead(), one("a1", 2, Status::Completed, NOW, "lea"));

    let off = switch(&b, "nord", &[(Capability::CountPersons, false)]);
    b.ok(&lead(), off);
    b.ok(&anna(), one("a1", 3, Status::Completed, NOW, "anna"));
    assert_eq!(b.no(&anna(), persons(5)), NOT_ALLOWED);
    let pause = |persons| Body::RunUpdate { id: LaufId::new("l1"), persons, join: None, paused: Some(true), at: None };
    assert_eq!(b.no(&anna(), pause(Some(5))), NOT_ALLOWED, "not along with something else either");
    b.ok(&anna(), pause(None));

    let off = switch(&b, "nord", &[(Capability::StartRun, false)]);
    b.ok(&lead(), off);
    assert_eq!(b.no(&anna(), run_start("l2", "a1")), NOT_ALLOWED);
    assert_eq!(b.no(&anna(), Body::RunEnd { id: LaufId::new("l1"), at: None }), NOT_ALLOWED);
    b.ok(&anna(), persons(5));
    assert!(!may_let_in(&b, &anna()), "guests come from who may start a Lauf");

    let off = switch(&b, "nord", &[(Capability::LetIn, false)]);
    b.ok(&lead(), off);
    assert!(!may_let_in(&b, &anna()) && may_let_in(&b, &lead()));
    b.ok(&anna(), run_start("l2", "a1"));
}

#[test]
fn changing_an_ended_lauf_is_the_leads_until_it_is_switched_on() {
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    b.now = NOW + 1_000_000;
    b.ok(&anna(), Body::RunEnd { id: LaufId::new("l1"), at: None });
    let with = |b: &Bench, persons| {
        let lauf = &b.world.laeufe[&LaufId::new("l1")];
        Body::RunCorrect { id: lauf.id.clone(), seen: lauf.changes(), uhr: vec![Change { at: NOW, persons, paused: false }], ended_at: lauf.ended_at }
    };
    let (four, five) = (with(&b, 4), with(&b, 5));
    assert_eq!(b.no(&anna(), four.clone()), NOT_ALLOWED);
    b.ok(&lead(), four);
    assert_eq!(b.no(&anna(), five), NOT_ALLOWED);
    let on = switch(&b, "nord", &[(Capability::EditEnded, true)]);
    b.ok(&lead(), on);
    let five = with(&b, 5);
    b.ok(&anna(), five);
    assert_eq!(b.world.laeufe[&LaufId::new("l1")].persons, 5);
}

#[test]
fn switches_reach_the_members_of_that_gruppe_and_nobody_else() {
    let mut b = Bench::furnished();
    let off = switch(&b, "nord", &[(Capability::Mark, false)]);
    b.ok(&lead(), off);
    let mark = |n, who: &str, sheet: &str| one(sheet, n, Status::Completed, NOW, who);
    for who in [lead(), admin()] {
        b.ok(&who, mark(1, &who.principal, "a1"));
    }
    b.ok(&ben(), mark(1, "ben", "a2"));
    // somebody invited into one Gebiet of the Gruppe works for it
    let mut into_one = anna();
    into_one.access.grants[0].scope = Scope::Gebiet { org: org(), aktion: aktion(), gebiet: gebiet("a1") };
    assert_eq!(b.no(&into_one, mark(2, "anna", "a1")), NOT_ALLOWED);
    // a guest has what who let them in had, not what the Members have
    b.ok(&lead(), run_start("l1", "a1"));
    b.ok(&guest("gast", &["l1"]), mark(3, "gast", "a1"));
    // what was said for one person counts more than what holds for all
    let mut trusted = anna();
    trusted.access.grants[0].plus.push(Capability::Mark);
    b.ok(&trusted, mark(4, "anna", "a1"));
    let on = switch(&b, "nord", &[(Capability::EditEnded, true)]);
    b.ok(&lead(), on);
    let mut short = anna();
    short.access.grants[0].minus.push(Capability::EditEnded);
    b.ok(&lead(), Body::RunEnd { id: LaufId::new("l1"), at: None });
    let clock = Body::RunCorrect { id: LaufId::new("l1"), seen: Vec::new(), uhr: Vec::new(), ended_at: Some(NOW) };
    assert_eq!(b.no(&short, clock.clone()), NOT_ALLOWED);
    assert_ne!(b.no(&anna(), clock), NOT_ALLOWED);
}

/// "Afterwards" is no way around the switches for what happens now.
#[test]
fn putting_an_ended_lauf_right_does_not_open_a_running_one() {
    let mut b = Bench::furnished();
    b.ok(&lead(), run_start("l1", "a1"));
    let some = switch(&b, "nord", &[(Capability::EditEnded, true), (Capability::CountPersons, false), (Capability::StartRun, false)]);
    b.ok(&lead(), some);
    let uhr = vec![Change { at: NOW, persons: 9, paused: true }];
    let clock = Body::RunCorrect { id: LaufId::new("l1"), seen: b.world.laeufe[&LaufId::new("l1")].changes(), uhr, ended_at: None };
    assert_eq!(b.no(&anna(), clock.clone()), NOT_ALLOWED);
    b.ok(&lead(), clock);
}

#[test]
fn nobody_switches_on_what_they_may_not_do() {
    let mut b = Bench::furnished();
    let mut short = lead();
    short.access.grants[0].minus.push(Capability::EditEnded);
    let on = switch(&b, "nord", &[(Capability::EditEnded, true)]);
    assert_eq!(b.no(&short, on.clone()), NOT_ALLOWED);
    b.ok(&lead(), on);
    // what is on already is not theirs to give, only to leave or to take
    let less = switch(&b, "nord", &[(Capability::EditEnded, true), (Capability::Mark, false)]);
    b.ok(&short, less);
    let mut trusted = anna();
    trusted.access.grants[0].plus.push(Capability::ManageGroup);
    let all = switch(&b, "nord", &[]);
    assert_eq!(b.no(&trusted, all.clone()), NOT_ALLOWED, "a Member who may change the Gruppe does not lift what the lead has switched off");
    b.ok(&lead(), all);
    let there = switch(&b, "sued", &[(Capability::Mark, false)]);
    assert_eq!(b.no(&lead(), there), Reason::Forbidden { why: Why::OutOfScope }, "nor in another Gruppe");
}

/// Switched off at home means switched off in the open Lauf of another Gruppe too, but it takes nobody out of it.
#[test]
fn a_switch_goes_along_into_a_lauf_for_all_and_moves_no_sight() {
    let mut b = Bench::furnished();
    let LaufIn { id, blatt, persons, at, .. } = match run_start("l1", "a2") {
        Body::RunStart { run } => run,
        other => panic!("{other:?}"),
    };
    b.ok(&ben(), Body::RunStart { run: LaufIn { id, blatt, persons, at, join: Join::Alle, sonder: false } });
    b.ok(&anna(), one("a2", 1, Status::Completed, NOW, "anna"));
    let off = switch(&b, "nord", &[(Capability::Mark, false)]);
    b.ok(&lead(), off);
    assert_eq!(b.no(&anna(), one("a2", 2, Status::Completed, NOW, "anna")), NOT_ALLOWED);
    let who = anna();
    let cx = Ctx::new(&b.frame.org, &b.frame.aktion, &who, &b.world, b.now, &b.frame.limits);
    let a2 = &b.world.gebiete[&gebiet("a2")].value;
    assert!(cx.may_in(fm_domain::Action::Read, a2, &a2.blatt(Aufgabe::Verteilen).unwrap()));
    // somebody of two Gruppen marks if one of them lets them, in whatever order they joined
    b.ok(&admin(), new_gruppe("west"));
    let west = Grant::new(Role::Member, Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe("west") });
    for (n, first) in [(3, true), (4, false)] {
        let mut both = anna();
        both.access.grants.insert(usize::from(first), west.clone());
        b.ok(&both, one("a2", n, Status::Completed, NOW, "anna"));
    }
}

#[test]
fn only_what_differs_is_kept_and_only_what_a_team_may_decide() {
    let mut b = Bench::furnished();
    let kept = |b: &Bench| b.world.gruppen[&gruppe("nord")].value.schalter.clone();
    let same = switch(&b, "nord", &[(Capability::Mark, true), (Capability::EditEnded, false)]);
    assert_eq!(b.ok(&lead(), same), (0, 1), "the standard said again is nothing");
    let some = switch(&b, "nord", &[(Capability::Mark, false), (Capability::LetIn, true), (Capability::EditEnded, true)]);
    b.ok(&lead(), some);
    let differs = BTreeMap::from([(Capability::Mark, false), (Capability::EditEnded, true)]);
    assert_eq!(kept(&b), differs);
    // a device that says nothing about them (an edit of the name) leaves them
    let renamed = Body::Gruppe { gruppe: GruppeIn { name: "Norden".into(), ..GruppeIn::of(&b.world.gruppen[&gruppe("nord")].value) } };
    assert!(!b.run(&lead(), renamed).rights_moved);
    assert_eq!(kept(&b), differs);
    for c in Capability::ALL.into_iter().filter(|c| !Capability::OF_A_TEAM.contains(c)) {
        let more = switch(&b, "nord", &[(c, true)]);
        assert_eq!(b.no(&lead(), more), Reason::BadValue, "{c:?} is not the lead's to give");
    }
    let none = switch(&b, "nord", &[]);
    b.ok(&lead(), none);
    assert!(kept(&b).is_empty());
}

#[test]
fn a_gruppe_stored_before_there_were_switches_has_the_standard() {
    let old = r#"{"id":"nord","name":"Nord","color":1,"rev":3}"#;
    let mut gruppe: fm_domain::Gruppe = serde_json::from_str(old).unwrap();
    assert!(gruppe.schalter.is_empty());
    assert_eq!(serde_json::to_string(&gruppe).unwrap(), old, "and is written as before");
    gruppe.schalter.insert(Capability::EditEnded, true);
    let text = serde_json::to_string(&gruppe).unwrap();
    assert!(text.contains(r#""schalter":{"edit-ended":true}"#), "{text}");
    assert_eq!(serde_json::from_str::<fm_domain::Gruppe>(&text).unwrap(), gruppe);
}

/// What the switches can do, the lead can do: nobody gives what they lack.
#[test]
fn a_lead_has_everything_a_team_can_be_given() {
    let lead = Grant::new(Role::Lead, lead().access.grants[0].scope.clone());
    assert!(Capability::OF_A_TEAM.into_iter().all(|c| lead.has(c)));
    assert!(fm_domain::Action::OF_A_TEAM.into_iter().map(|a| a.capability()).eq(Capability::OF_A_TEAM.into_iter().map(Some)));
}

/// What is switched off for them holds too where they take a Gebiet over that is nobody's, and when they hand in late what they did there.
#[test]
fn the_switches_go_along_when_a_member_collects() {
    for (capability, body) in [
        (Capability::Mark, one("a1!e", 1, Status::Completed, NOW, "anna")),
        (Capability::CountPersons, Body::RunUpdate { id: LaufId::new("s1"), persons: Some(2), join: None, paused: None, at: Some(NOW) }),
    ] {
        let mut b = Bench::furnished();
        // she reads everywhere, so that she may take it over
        let mut both = anna();
        both.access.grants.extend(viewer().access.grants);
        b.ok(&both, collect("s1", "a1"));
        b.ok(&both, body.clone());
        let off = switch(&b, "nord", &[(capability, false)]);
        b.ok(&lead(), off);
        let again = match body {
            Body::Marks { .. } => one("a1!e", 2, Status::Completed, NOW, "anna"),
            _ => Body::RunUpdate { id: LaufId::new("s1"), persons: Some(3), join: None, paused: None, at: Some(NOW) },
        };
        assert_eq!(b.no(&both, again.clone()), NOT_ALLOWED);
        b.now += 1_000;
        b.ok(&both, release("a1"));
        assert!(matches!(b.no(&both, again), Reason::Forbidden { .. } | Reason::RunEnded));
    }
}

/// In what is given to her Gruppe a Member joins, says it is done and takes that back, whichever of the two is switched off. To begin there is another matter.
#[test]
fn whoever_works_there_collects_along_whatever_is_switched_off() {
    let done = |yes| fertig("a1!e", yes);
    for off in [Capability::StartRun, Capability::Mark] {
        let mut b = Bench::furnished();
        b.ok(&admin(), collected_by(area("a1", fm_domain::Art::Austeilen, Some("nord"), None, square(0, 0), 1), "nord"));
        let body = switch(&b, "nord", &[(off, false)]);
        b.ok(&lead(), body);
        if off == Capability::StartRun {
            assert_eq!(b.no(&anna(), collect("s0", "a1")), NOT_ALLOWED);
        }
        b.ok(&lead(), collect("s1", "a1"));
        b.ok(&anna(), collect("s1", "a1"));
        let paused = Body::RunUpdate { id: LaufId::new("s1"), persons: None, join: None, paused: Some(true), at: None };
        b.ok(&anna(), paused);
        b.now += 1_000;
        b.ok(&anna(), done(true));
        b.now += 1_000;
        b.ok(&anna(), done(false));
        assert!(b.world.laeufe[&LaufId::new("s1")].is_dabei("anna"), "{off:?}");
    }
    // what is nobody's she takes over as anybody does, but not to hold it and do nothing in it
    for (off, may) in [(Capability::StartRun, true), (Capability::Mark, false)] {
        let mut b = Bench::furnished();
        let body = switch(&b, "nord", &[(off, false)]);
        b.ok(&lead(), body);
        let mut both = anna();
        both.access.grants.extend(viewer().access.grants);
        if may {
            b.ok(&both, collect("s1", "a1"));
        } else {
            assert_eq!(b.no(&both, collect("s1", "a1")), NOT_ALLOWED);
            // a right in another Aktion, where she may mark, changes nothing here
            let scope = fm_rights::Scope::Gruppe { org: org(), aktion: fm_rights::AktionId::new("elsewhere"), gruppe: fm_rights::GruppeId::new("x") };
            both.access.grants.push(fm_rights::Grant::new(fm_rights::Role::Member, scope));
            assert_eq!(b.no(&both, collect("s1", "a1")), NOT_ALLOWED);
        }
    }
}
