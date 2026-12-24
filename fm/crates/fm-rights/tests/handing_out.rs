//! Handing out, changing and taking away: nobody gives more than they have, and not for longer.
mod support;

use fm_rights::{decide, hand_out, let_in, may_put_out, may_take, Action, Aufgabe, Capability, Denial, Grant, LaufId, Resource, Role, Scope, GUEST_MS};
use support::*;

fn member() -> Grant {
    Grant::new(Role::Member, at_gruppe("a1", "nord"))
}
fn lead() -> Grant {
    Grant::new(Role::Lead, at_gruppe("a1", "nord"))
}

#[test]
fn a_capability_is_handed_on_only_by_who_has_it() {
    let draws = Grant { plus: vec![Capability::DrawArea], ..member() };
    assert_eq!(hand_out(&set(vec![lead()]), NOW, draws.clone()), Ok(draws.clone()), "a Lead draws, and lets a Member draw");
    let secures = Grant { plus: vec![Capability::ManageSecurity], ..member() };
    assert_eq!(hand_out(&set(vec![lead()]), NOW, secures.clone()), Err(Denial::CannotHandOut));
    let owner = set(vec![Grant::new(Role::Owner, at_org())]);
    assert_eq!(hand_out(&owner, NOW, secures.clone()), Ok(secures));
    // what was taken from the Lead they cannot give either, not even as a part of a role
    let blind = set(vec![Grant { minus: vec![Capability::SeeLocations], ..lead() }]);
    assert_eq!(hand_out(&blind, NOW, member()), Err(Denial::CannotHandOut));
    let without = Grant { minus: vec![Capability::SeeLocations], ..member() };
    assert_eq!(hand_out(&blind, NOW, without.clone()), Ok(without));
}

#[test]
fn a_member_who_may_manage_people_brings_in_members_only() {
    let me = set(vec![Grant { plus: vec![Capability::ManagePeople], ..member() }]);
    assert_eq!(hand_out(&me, NOW, member()), Ok(member()));
    assert_eq!(hand_out(&me, NOW, lead()), Err(Denial::CannotHandOut));
    assert_eq!(hand_out(&set(vec![member()]), NOW, member()), Err(Denial::MissingCapability));
    // in a single Gebiet they only distribute: nobody comes in through them who sees what is collected there
    let there = set(vec![Grant { plus: vec![Capability::ManagePeople], ..Grant::new(Role::Member, at_gebiet("a1", "x1")) }]);
    assert!(hand_out(&there, NOW, Grant::new(Role::Member, at_gebiet("a1", "x1"))).is_ok());
    assert_eq!(hand_out(&there, NOW, Grant::new(Role::Viewer, at_gebiet("a1", "x1"))), Err(Denial::CannotHandOut));
}

#[test]
fn nothing_handed_out_lasts_longer_than_the_right_to_hand_it_out() {
    let me = set(vec![lead().until(5_000)]);
    assert_eq!(hand_out(&me, NOW, member()), Ok(member().until(5_000)));
    assert_eq!(hand_out(&me, NOW, member().until(9_000)), Ok(member().until(5_000)));
    assert_eq!(hand_out(&me, NOW, member().until(2_000)), Ok(member().until(2_000)));
    assert_eq!(hand_out(&me, 5_000, member()), Err(Denial::Expired));
}

/// Taking a Gebiet over gives a Helper more than the invitation says: that counts too.
#[test]
fn a_helper_is_measured_by_what_follows_from_taking_a_gebiet_over() {
    let me = set(vec![Grant { minus: vec![Capability::Mark], ..Grant::new(Role::Admin, at_aktion("a1")) }]);
    let helper = Grant::new(Role::Helper, at_aktion("a1"));
    assert_eq!(hand_out(&me, NOW, helper.clone()), Err(Denial::CannotHandOut));
    let without = Grant { minus: vec![Capability::Mark], ..helper };
    assert_eq!(hand_out(&me, NOW, without.clone()), Ok(without));
    let collects = Grant { plus: vec![Capability::Collect], ..Grant::new(Role::Viewer, at_aktion("a1")) };
    assert_eq!(hand_out(&me, NOW, collects), Err(Denial::CannotHandOut), "whatever the role is called");
}

#[test]
fn an_owner_is_one_without_limits() {
    let owner = set(vec![Grant::new(Role::Owner, at_org())]);
    let another = Grant::new(Role::Owner, at_org());
    assert_eq!(hand_out(&owner, NOW, another.clone()), Ok(another.clone()));
    assert_eq!(hand_out(&owner, NOW, another.clone().until(9_000)), Err(Denial::RoleScopeMismatch));
    assert_eq!(hand_out(&owner, NOW, Grant { minus: vec![Capability::ManagePeople], ..another.clone() }), Err(Denial::RoleScopeMismatch));
    // an owner with an end, from before that was refused, makes none
    let ending = set(vec![another.clone().until(9_000)]);
    assert_eq!(hand_out(&ending, NOW, another), Err(Denial::CannotHandOut));
}

#[test]
fn what_somebody_with_more_rights_added_does_not_protect_a_grant() {
    let raised = Grant { plus: vec![Capability::ManageSecurity], ..member() };
    assert!(may_take(&set(vec![lead()]), NOW, &raised).is_allowed());
    assert!(!may_take(&set(vec![lead()]), NOW, &lead()).is_allowed(), "a Lead does not remove a Lead");
    assert!(!may_take(&set(vec![member()]), NOW, &member()).is_allowed());
    let team = member().scope;
    let puts_out = |who: Grant, role: Role, scope: &Scope| may_put_out(&set(vec![who]), NOW, role, scope).is_allowed();
    assert!(puts_out(lead(), Role::Member, &team) && !puts_out(lead(), Role::Lead, &team) && !puts_out(member(), Role::Member, &team));
    let owner = Grant::new(Role::Owner, Scope::Organisation { org: team.org().clone() });
    assert!(
        puts_out(owner.clone(), Role::Lead, &team)
            && !puts_out(owner.clone(), Role::Admin, &owner.scope)
            && !puts_out(owner.clone(), Role::Owner, &owner.scope)
    );
    // whom somebody without a capability let in, or somebody else did, they can also show the door
    let me = set(vec![Grant { minus: vec![Capability::Mark], ..Grant::new(Role::Admin, at_aktion("a1")) }]);
    for grant in [member(), Grant { minus: vec![Capability::Mark], ..Grant::new(Role::Helper, at_aktion("a1")) }, Grant::new(Role::Guest, at_lauf("a1", "l1"))]
    {
        assert!(may_take(&me, NOW, &grant).is_allowed(), "{grant:?}");
    }
}

/// The switches of a Gruppe are not known where rights are handed out, and what is added for one person goes before them.
#[test]
fn a_member_who_manages_people_adds_nothing_their_gruppe_may_have_switched_off() {
    let manager = Grant { plus: vec![Capability::ManagePeople], ..member() };
    for capability in Capability::OF_A_TEAM {
        let wanted = Grant { plus: vec![capability], ..member() };
        assert_eq!(hand_out(&set(vec![manager.clone()]), NOW, wanted.clone()), Err(Denial::CannotHandOut), "{capability:?}");
        let own = Grant { plus: vec![Capability::ManagePeople, capability], ..member() };
        assert_eq!(hand_out(&set(vec![own]), NOW, wanted.clone()), Ok(wanted.clone()), "said for them too: {capability:?}");
        let lead = Grant::new(Role::Lead, member().scope);
        assert_eq!(hand_out(&set(vec![lead]), NOW, wanted.clone()), Ok(wanted), "{capability:?}");
    }
    assert_eq!(hand_out(&set(vec![manager]), NOW, member()), Ok(member()), "one like their own, with the same switches");
}

/// Whoever starts Läufe somewhere lets others into them, and gives them nothing they lack there.
#[test]
fn a_guest_is_let_in_by_who_may_start_a_lauf_there() {
    let there = Resource::gebiet(&org(), &aktion("a1"), &gebiet("x1"), Aufgabe::Verteilen, Some(&gruppe("nord")));
    let lauf = at_lauf("a1", "l1");
    // (at most for a day, however long who lets them in is there)
    let guest = Grant::new(Role::Guest, lauf.clone()).until(NOW + GUEST_MS);
    let ask = |grant: Grant| let_in(&set(vec![grant]), NOW, lauf.clone(), &there);
    assert_eq!(ask(member()), Ok(guest.clone()), "without managing people");
    assert_eq!(ask(member().until(5_000)), Ok(guest.clone().until(5_000)));
    assert_eq!(ask(Grant { minus: vec![Capability::SeeLocations], ..member() }), Ok(Grant { minus: vec![Capability::SeeLocations], ..guest.clone() }));
    assert_eq!(ask(Grant { minus: vec![Capability::Mark], ..member() }), Err(Denial::CannotHandOut));
    for needed in [Capability::StartRun, Capability::LetIn] {
        assert_eq!(ask(Grant { minus: vec![needed], ..member() }), Err(Denial::MissingCapability), "{needed:?}");
    }
    assert_eq!(ask(Grant::new(Role::Member, at_gruppe("a1", "sued"))), Err(Denial::OutOfScope));
    assert_eq!(ask(Grant::new(Role::Viewer, at_aktion("a1"))), Err(Denial::MissingCapability));
    let inside = Resource { laeufe: vec![LaufId::new("l1")], ..there.clone() };
    assert_eq!(let_in(&set(vec![guest.clone()]), NOW, lauf.clone(), &inside), Err(Denial::MissingCapability), "a guest lets nobody in");
    // two rights, each with a part: it holds as long as every part of it
    let parts = set(vec![Grant { minus: vec![Capability::Mark], ..member() }, member().until(5_000)]);
    assert_eq!(let_in(&parts, NOW, lauf, &there), Ok(guest.until(5_000)));
}

/// Also by who manages people there, and asks for more.
#[test]
fn nobody_makes_a_guest_for_longer_than_a_day() {
    let owner = set(vec![Grant::new(Role::Owner, at_org())]);
    let guest = Grant::new(Role::Guest, at_lauf("a1", "l1"));
    let day = guest.clone().until(NOW + GUEST_MS);
    assert_eq!(hand_out(&owner, NOW, guest.clone()), Ok(day.clone()));
    assert_eq!(hand_out(&owner, NOW, guest.clone().until(NOW + 365 * GUEST_MS)), Ok(day));
    assert_eq!(hand_out(&owner, NOW, guest.clone().until(NOW + 5)), Ok(guest.until(NOW + 5)));
    assert_eq!(hand_out(&owner, NOW, member()), Ok(member()), "a member stays until revoked");
}

#[test]
fn whatever_is_handed_out_the_giver_could_do_as_long_as_it_holds() {
    let (mut r, mut handed, mut refused) = (Lcg(64), 0, 0);
    for _ in 0..60_000 {
        let giver = set((0..1 + r.next() % 2).map(|_| random_grant(&mut r)).collect());
        let mut wanted = random_grant(&mut r);
        if r.next().is_multiple_of(2) && wanted.role.fits(&giver.grants[0].scope) {
            wanted.scope = giver.grants[0].scope.clone();
        }
        let Ok(given) = hand_out(&giver, 0, wanted.clone()) else {
            refused += 1;
            continue;
        };
        handed += 1;
        assert_eq!((given.role, &given.scope, &given.plus, &given.minus), (wanted.role, &wanted.scope, &wanted.plus, &wanted.minus));
        assert!(given.is_sound());
        let (res, now) = (random_resource(&mut r), r.next() % 3_000);
        for action in ACTIONS {
            // (that an Aktion is there, and its outlines, come with any grant)
            if action.capability().is_none() {
                continue;
            }
            // also what follows once they take the Gebiet over (which the giver could do as well)
            let mut holds = vec![given.clone()];
            let mut giver = giver.clone();
            if let (Some(aktion), Some(gebiet)) = (&res.aktion, &res.gebiet) {
                let there = Scope::Gebiet { org: org(), aktion: aktion.clone(), gebiet: gebiet.clone() };
                let collects = |g: &Grant| decide(&set(vec![g.clone()]), now, Action::Collect, &res).is_allowed();
                holds.extend(holds.clone().iter().filter(|g| collects(g)).map(|g| g.taken_over(there.clone())));
                giver.grants.extend(giver.grants.clone().iter().filter(|g| collects(g)).map(|g| g.taken_over(there.clone())));
            }
            if decide(&set(holds), now, action, &res).is_allowed() {
                assert!(decide(&giver, now, action, &res).is_allowed(), "{giver:?} handed out {given:?}: {action:?} on {res:?} at {now}");
            }
        }
    }
    assert!(handed > 1_000 && refused > 1_000, "enough of both to mean something: {handed}, {refused}");
}
