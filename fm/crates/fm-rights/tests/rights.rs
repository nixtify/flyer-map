//! The rights model as scenarios (one per role and attack) and as properties over random grant sets (fixed seed).
mod support;

use fm_rights::{decide, may_enter, may_grant, AccessSet, Action, Aufgabe, Decision, Denial, Grant, LaufId, OrgId, Resource, Role, Scope};
use support::*;

#[test]
fn a_member_works_in_the_gebiete_of_the_own_gruppe_only() {
    let me = set(vec![Grant::new(Role::Member, at_gruppe("a1", "nord"))]);
    assert!(decide(&me, NOW, Action::Mark, &verteil("a1", "x1", "nord")).is_allowed());
    assert!(decide(&me, NOW, Action::Annotate, &verteil("a1", "x1", "nord")).is_allowed());
    assert_eq!(decide(&me, NOW, Action::Mark, &verteil("a1", "x2", "sued")), Decision::Deny(Denial::OutOfScope));
    assert_eq!(decide(&me, NOW, Action::Mark, &verteil("a2", "x1", "nord")), Decision::Deny(Denial::OutOfScope), "same names in another Aktion");
    assert_eq!(decide(&me, NOW, Action::DrawArea, &verteil("a1", "x1", "nord")), Decision::Deny(Denial::MissingCapability));
    assert_eq!(decide(&me, NOW, Action::Mark, &abhol("a1", "h1")), Decision::Deny(Denial::OutOfScope), "Abholen has no Gruppe");
    assert_eq!(decide(&me, NOW, Action::ManagePeople, &Resource::aktion(&org(), &aktion("a1"))), Decision::Deny(Denial::OutOfScope));
}

#[test]
fn a_member_sees_the_outlines_of_the_other_gruppen_but_not_their_marks() {
    let me = set(vec![Grant::new(Role::Member, at_gruppe("a1", "nord"))]);
    assert!(decide(&me, NOW, Action::Enter, &Resource::aktion(&org(), &aktion("a1"))).is_allowed());
    assert!(decide(&me, NOW, Action::Outline, &verteil("a1", "x2", "sued")).is_allowed());
    assert_eq!(decide(&me, NOW, Action::Read, &verteil("a1", "x2", "sued")), Decision::Deny(Denial::OutOfScope));
    assert_eq!(decide(&me, NOW, Action::Outline, &abhol("a1", "h1")), Decision::Deny(Denial::WrongAufgabe), "Abholen is another world");
    assert!(!may_enter(&me, NOW, &org(), &aktion("a2")));
}

#[test]
fn a_gruppe_collects_where_the_gebiet_is_given_to_it() {
    let me = set(vec![Grant::new(Role::Member, at_gruppe("a1", "nord"))]);
    let collect = |x: &str, g: &str| Resource::gebiet(&org(), &aktion("a1"), &gebiet(x), Aufgabe::Einsammeln, Some(&gruppe(g)));
    assert!(decide(&me, NOW, Action::Mark, &collect("x1", "nord")).is_allowed());
    assert_eq!(decide(&me, NOW, Action::Read, &collect("x1", "sued")), Decision::Deny(Denial::OutOfScope));
    assert!(decide(&me, NOW, Action::Outline, &collect("x1", "sued")).is_allowed(), "the outlines of what Gruppen work in are known to all of them");
}

/// The link of a Lauf invites as a Member of its Gebiet: to distribute there, not to read or change what is collected.
#[test]
fn a_guest_of_one_gebiet_only_distributes() {
    let guest = set(vec![Grant::new(Role::Member, at_gebiet("a1", "x1"))]);
    assert!(decide(&guest, NOW, Action::Mark, &verteil("a1", "x1", "nord")).is_allowed());
    for action in [Action::Read, Action::Mark, Action::Annotate, Action::StartRun] {
        assert_eq!(decide(&guest, NOW, action, &abhol("a1", "x1")), Decision::Deny(Denial::WrongAufgabe), "{action:?}");
    }
}

#[test]
fn a_helper_takes_a_gebiet_over_and_marks_only_there() {
    let invited = set(vec![Grant::new(Role::Helper, at_aktion("a1"))]);
    assert!(decide(&invited, NOW, Action::Collect, &abhol("a1", "h1")).is_allowed());
    assert_eq!(decide(&invited, NOW, Action::Mark, &abhol("a1", "h1")), Decision::Deny(Denial::MissingCapability), "invited, not yet taken over");
    assert_eq!(decide(&invited, NOW, Action::Read, &verteil("a1", "x1", "nord")), Decision::Deny(Denial::WrongAufgabe));
    let working = set(vec![Grant::new(Role::Helper, at_aktion("a1")), Grant::new(Role::Helper, at_gebiet("a1", "h1"))]);
    assert!(decide(&working, NOW, Action::Mark, &abhol("a1", "h1")).is_allowed());
    assert_eq!(decide(&working, NOW, Action::Mark, &abhol("a1", "h2")), Decision::Deny(Denial::MissingCapability), "only the Gebiet taken over");
}

#[test]
fn grants_run_out() {
    let me = set(vec![Grant::new(Role::Member, at_gruppe("a1", "nord")).until(2_000)]);
    assert!(decide(&me, 1_999, Action::Mark, &verteil("a1", "x1", "nord")).is_allowed());
    assert_eq!(decide(&me, 2_000, Action::Mark, &verteil("a1", "x1", "nord")), Decision::Deny(Denial::Expired));
    assert!(!may_enter(&me, 2_000, &org(), &aktion("a1")));
    assert_eq!(decide(&AccessSet::default(), NOW, Action::Read, &Resource::aktion(&org(), &aktion("a1"))), Decision::Deny(Denial::NoGrant));
}

#[test]
fn another_organisation_is_a_stranger() {
    let other = OrgId::new("other");
    let boss = set(vec![Grant::new(Role::Owner, Scope::Organisation { org: other })]);
    assert_eq!(decide(&boss, NOW, Action::ManageSecurity, &Resource::organisation(&org())), Decision::Deny(Denial::OutOfScope));
    assert!(!may_enter(&boss, NOW, &org(), &aktion("a1")));
}

#[test]
fn people_are_handed_out_without_escalation() {
    let lead = set(vec![Grant::new(Role::Lead, at_gruppe("a1", "nord"))]);
    assert!(may_grant(&lead, NOW, Role::Member, &at_gruppe("a1", "nord")).is_allowed());
    assert_eq!(may_grant(&lead, NOW, Role::Lead, &at_gruppe("a1", "nord")), Decision::Deny(Denial::CannotHandOut));
    assert_eq!(may_grant(&lead, NOW, Role::Member, &at_gruppe("a1", "sued")), Decision::Deny(Denial::OutOfScope));
    assert_eq!(may_grant(&lead, NOW, Role::Admin, &at_aktion("a1")), Decision::Deny(Denial::OutOfScope));
    assert_eq!(may_grant(&lead, NOW, Role::Lead, &at_aktion("a1")), Decision::Deny(Denial::RoleScopeMismatch));
    let admin = set(vec![Grant::new(Role::Admin, at_aktion("a1"))]);
    assert!(may_grant(&admin, NOW, Role::Lead, &at_gruppe("a1", "sued")).is_allowed());
    assert!(may_grant(&admin, NOW, Role::Helper, &at_aktion("a1")).is_allowed());
    assert_eq!(may_grant(&admin, NOW, Role::Owner, &at_org()), Decision::Deny(Denial::OutOfScope));
    assert_eq!(may_grant(&admin, NOW, Role::Admin, &at_aktion("a2")), Decision::Deny(Denial::OutOfScope));
    let member = set(vec![Grant::new(Role::Member, at_gruppe("a1", "nord"))]);
    assert_eq!(may_grant(&member, NOW, Role::Viewer, &at_gruppe("a1", "nord")), Decision::Deny(Denial::MissingCapability));
    let owner = set(vec![Grant::new(Role::Owner, at_org())]);
    assert!(may_grant(&owner, NOW, Role::Owner, &at_org()).is_allowed());
    assert!(may_grant(&owner, NOW, Role::Helper, &at_gebiet("a9", "h1")).is_allowed());
}

/// A guest knows the Lauf they joined and nothing else of the Aktion.
#[test]
fn a_guest_of_a_lauf_sees_the_place_it_is_in_and_nothing_else() {
    let guest = set(vec![Grant::new(Role::Guest, at_lauf("a1", "l1"))]);
    let there = Resource { laeufe: vec![LaufId::new("l1"), LaufId::new("l2")], ..verteil("a1", "x1", "nord") };
    let without = verteil("a1", "x1", "nord");
    for action in [Action::Outline, Action::Read, Action::Mark] {
        assert!(decide(&guest, NOW, action, &there).is_allowed(), "{action:?}");
        assert!(!decide(&guest, NOW, action, &without).is_allowed(), "{action:?} where the Lauf is not (or no longer)");
    }
    assert!(!decide(&guest, NOW, Action::StartRun, &there).is_allowed());
    let aktion = Resource::aktion(&org(), &aktion("a1"));
    assert!(decide(&guest, NOW, Action::Enter, &aktion).is_allowed() && !decide(&guest, NOW, Action::Overview, &aktion).is_allowed());
    assert!(decide(&set(vec![Grant::new(Role::Member, at_gebiet("a1", "x1"))]), NOW, Action::Overview, &aktion).is_allowed());
}

// ---------- properties over random grant sets ----------

#[test]
fn removing_a_grant_never_allows_more_and_adding_never_allows_less() {
    let mut r = Lcg(61);
    let mut allowed = 0;
    for _ in 0..4000 {
        let grants: Vec<Grant> = (0..1 + r.next() % 4).map(|_| random_grant(&mut r)).collect();
        let (res, action, now) = (random_resource(&mut r), r.pick(&ACTIONS), r.next() % 3_000);
        let full = decide(&set(grants.clone()), now, action, &res).is_allowed();
        allowed += usize::from(full);
        for skip in 0..grants.len() {
            let fewer: Vec<Grant> = grants.iter().enumerate().filter(|(i, _)| *i != skip).map(|(_, g)| g.clone()).collect();
            if decide(&set(fewer), now, action, &res).is_allowed() {
                assert!(full, "removing a grant allowed something new: {grants:?} {action:?} {res:?}");
            }
        }
    }
    assert!(allowed > 300, "enough allowed cases to mean something: {allowed}");
}

#[test]
fn a_grant_in_one_place_never_reaches_another() {
    let mut r = Lcg(62);
    for _ in 0..4000 {
        let g = random_grant(&mut r);
        let (res, action) = (random_resource(&mut r), r.pick(&ACTIONS));
        let me = set(vec![g.clone()]);
        if !matches!(action, Action::Enter | Action::Overview | Action::Outline) && decide(&me, 0, action, &res).is_allowed() {
            // the resource must lie inside the scope
            let inside = match &g.scope {
                Scope::Organisation { .. } => true,
                Scope::Aktion { aktion, .. } => res.aktion.as_ref() == Some(aktion),
                Scope::Gruppe { aktion, gruppe, .. } => res.aktion.as_ref() == Some(aktion) && res.gruppe.as_ref() == Some(gruppe),
                Scope::Gebiet { aktion, gebiet, .. } => res.aktion.as_ref() == Some(aktion) && res.gebiet.as_ref() == Some(gebiet),
                Scope::Lauf { aktion, lauf, .. } => res.aktion.as_ref() == Some(aktion) && res.laeufe.contains(lauf),
            };
            let in_a_gruppe = matches!(&g.scope, Scope::Gruppe { aktion, .. } if res.aktion.as_ref() == Some(aktion));
            let open = action == Action::Collect && in_a_gruppe && res.gruppe.is_none() && res.aufgabe == Some(Aufgabe::Einsammeln);
            assert!(inside || open, "{g:?} allowed {action:?} on {res:?}");
        }
    }
}

#[test]
fn nobody_works_in_the_wrong_task() {
    let mut r = Lcg(63);
    for _ in 0..4000 {
        let g = random_grant(&mut r);
        let res = random_resource(&mut r);
        for action in [Action::Mark, Action::Annotate, Action::DrawArea, Action::Collect, Action::Read] {
            if decide(&set(vec![g.clone()]), 0, action, &res).is_allowed() {
                if let Some(aufgabe) = res.aufgabe {
                    assert!(g.role.works_in(aufgabe, &g.scope), "{:?} allowed {action:?} in {aufgabe:?}", g.role);
                }
            }
        }
    }
}

/// Taking a Gebiet over shows no other: whoever collects in one sees the outlines their own grants show, and no more when it is over.
#[test]
fn collecting_in_one_gebiet_shows_no_outline_of_another() {
    let own = Grant::new(Role::Member, at_gruppe("a1", "sued"));
    let me = set(vec![own.clone(), own.taken_over(at_gebiet("a1", "h1"))]);
    assert!(decide(&me, NOW, Action::Outline, &abhol("a1", "h1")).is_allowed());
    assert!(!decide(&me, NOW, Action::Outline, &abhol("a1", "h2")).is_allowed());
}
