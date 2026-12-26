//! The one decision function. A request brings the caller's grants (loaded once, at the edge); everything allowed or forbidden is answered here.
use crate::{Action, AktionId, Aufgabe, Capability, Grant, OrgId, Resource, Role, Scope};
use serde::{Deserialize, Serialize};

/// All grants of one session. Cheap to build, cheap to ask.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessSet {
    pub grants: Vec<Grant>,
}

impl AccessSet {
    pub fn new(grants: Vec<Grant>) -> AccessSet {
        AccessSet { grants }
    }

    pub fn active(&self, now: u64) -> impl Iterator<Item = &Grant> {
        self.grants.iter().filter(move |g| g.is_active(now))
    }
}

/// Why something is refused. For the audit log and for a useful hint in the app; never used to decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denial {
    /// No grants at all.
    NoGrant,
    /// Grants exist but all have run out.
    Expired,
    /// Grants exist, but not for this place.
    OutOfScope,
    /// A grant covers the place, but its role does not work in this task (a Helper does not distribute).
    WrongAufgabe,
    /// A grant covers the place, but its role lacks the capability.
    MissingCapability,
    /// The role does not fit the scope it should be handed out at.
    RoleScopeMismatch,
    /// The giver may not hand out that role there.
    CannotHandOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny(Denial),
}

impl Decision {
    pub fn is_allowed(self) -> bool {
        self == Decision::Allow
    }
}

/// Does a grant at `scope` reach `resource`?
fn covers(scope: &Scope, resource: &Resource) -> bool {
    if scope.org() != &resource.org {
        return false;
    }
    match scope {
        Scope::Organisation { .. } => true,
        Scope::Aktion { aktion, .. } => resource.aktion.as_ref() == Some(aktion),
        Scope::Gruppe { aktion, gruppe, .. } => resource.aktion.as_ref() == Some(aktion) && resource.gruppe.as_ref() == Some(gruppe),
        Scope::Gebiet { aktion, gebiet, .. } => resource.aktion.as_ref() == Some(aktion) && resource.gebiet.as_ref() == Some(gebiet),
        Scope::Lauf { aktion, lauf, .. } => resource.aktion.as_ref() == Some(aktion) && resource.laeufe.contains(lauf),
    }
}

/// Is `inner` the same place as `outer` or inside it? (That a Gebiet is a Gruppe's, or a Lauf in a Gebiet, cannot be known
/// from the scopes alone.)
fn contains(outer: &Scope, inner: &Scope) -> bool {
    if outer.org() != inner.org() {
        return false;
    }
    match (outer, inner) {
        (Scope::Organisation { .. }, _) => true,
        (Scope::Aktion { aktion, .. }, other) => other.aktion() == Some(aktion),
        (a @ Scope::Gruppe { .. }, b @ Scope::Gruppe { .. })
        | (a @ Scope::Gebiet { .. }, b @ Scope::Gebiet { .. })
        | (a @ Scope::Lauf { .. }, b @ Scope::Lauf { .. }) => a == b,
        _ => false,
    }
}

/// Does the grant touch this Aktion at all (any scope on the way down to it, or the Organisation above it)?
fn touches(scope: &Scope, org: &OrgId, aktion: &AktionId) -> bool {
    scope.org() == org && scope.aktion().is_none_or(|a| a == aktion)
}

/// What no Gruppe collects in is anybody's to take over, whichever Gruppe they work in. (Whoever was let into a single Gebiet or Lauf stays there.)
fn open_to(grant: &Grant, resource: &Resource) -> bool {
    let free = resource.gebiet.is_some() && resource.gruppe.is_none() && resource.aufgabe == Some(Aufgabe::Einsammeln);
    let in_a_gruppe = matches!(grant.scope, Scope::Gruppe { .. });
    free && in_a_gruppe && resource.aktion.as_ref().is_some_and(|aktion| touches(&grant.scope, &resource.org, aktion))
}

/// The decision. Pure: grants, the time and the question are all it needs.
pub fn decide(access: &AccessSet, now: u64, action: Action, resource: &Resource) -> Decision {
    if access.grants.is_empty() {
        return Decision::Deny(Denial::NoGrant);
    }
    let active: Vec<&Grant> = access.active(now).collect();
    if active.is_empty() {
        return Decision::Deny(Denial::Expired);
    }
    match action {
        Action::Enter => {
            let in_aktion = resource
                .aktion
                .as_ref()
                .map_or_else(|| active.iter().any(|g| g.scope.org() == &resource.org), |a| active.iter().any(|g| touches(&g.scope, &resource.org, a)));
            if in_aktion {
                Decision::Allow
            } else {
                Decision::Deny(Denial::OutOfScope)
            }
        }
        Action::Overview => {
            let whole = |g: &&&Grant| !matches!(g.scope, Scope::Lauf { .. });
            let sees = resource.aktion.as_ref().is_some_and(|a| active.iter().filter(whole).any(|g| touches(&g.scope, &resource.org, a)));
            if sees {
                Decision::Allow
            } else {
                Decision::Deny(Denial::OutOfScope)
            }
        }
        Action::Outline => {
            let Some(aktion) = resource.aktion.as_ref() else { return Decision::Deny(Denial::OutOfScope) };
            let mut seen = false;
            // (a guest of a Lauf knows of no other Gebiet by that, nor does whoever took one over: what else they see follows from their own grants)
            let here = |g: &Grant| matches!((&g.scope, g.role), (Scope::Lauf { .. }, _) | (Scope::Gebiet { .. }, Role::Helper));
            let knows = |g: &&&Grant| if here(g) { covers(&g.scope, resource) } else { touches(&g.scope, &resource.org, aktion) };
            for g in active.iter().filter(knows) {
                seen = true;
                if resource.aufgabe.is_none_or(|a| g.role.sees_outlines(a, &g.scope, resource.gruppe.is_some())) {
                    return Decision::Allow;
                }
            }
            Decision::Deny(if seen { Denial::WrongAufgabe } else { Denial::OutOfScope })
        }
        _ => {
            let Some(capability) = action.capability() else { return Decision::Deny(Denial::MissingCapability) };
            let mut reason = Denial::OutOfScope;
            for g in active.iter().filter(|g| covers(&g.scope, resource) || (action == Action::Collect && open_to(g, resource))) {
                if resource.aufgabe.is_some_and(|a| !g.role.works_in(a, &g.scope)) {
                    if reason == Denial::OutOfScope {
                        reason = Denial::WrongAufgabe;
                    }
                    continue;
                }
                if g.has(capability) {
                    return Decision::Allow;
                }
                reason = Denial::MissingCapability;
            }
            Decision::Deny(reason)
        }
    }
}

/// May the caller see that this Aktion exists and open it?
pub fn may_enter(access: &AccessSet, now: u64, org: &OrgId, aktion: &AktionId) -> bool {
    decide(access, now, Action::Enter, &Resource::aktion(org, aktion)).is_allowed()
}

/// How long a guest of a Lauf stays one at most (ms), however long the link or the Lauf is there: a day.
pub const GUEST_MS: u64 = 24 * 60 * 60 * 1000;

/// The grant as the caller may hand it out, or why not. It needs the right to manage people there and a role the giver may hand out. Nobody hands
/// out more than they have: not a capability they lack there (nor one that
/// follows from taking a Gebiet over), not in a task they do not work in, and nothing that lasts longer than their own (it is cut to that).
pub fn hand_out(access: &AccessSet, now: u64, grant: Grant) -> Result<Grant, Denial> {
    if !grant.is_sound() {
        return Err(Denial::RoleScopeMismatch);
    }
    if access.grants.is_empty() {
        return Err(Denial::NoGrant);
    }
    let own: Vec<&Grant> = access.active(now).filter(|g| contains(&g.scope, &grant.scope)).collect();
    if own.is_empty() {
        return Err(if access.active(now).next().is_none() { Denial::Expired } else { Denial::OutOfScope });
    }
    if !own.iter().any(|g| g.has(Capability::ManagePeople)) {
        return Err(Denial::MissingCapability);
    }
    // until when what is handed out can last: as long as the longest of the own grants that carry each part of it
    let mut end = if grant.role == Role::Guest { now.saturating_add(GUEST_MS) } else { u64::MAX };
    let mut rests_on = |carries: &dyn Fn(&Grant) -> bool| {
        let longest = own.iter().filter(|g| carries(g)).map(|g| g.not_after.unwrap_or(u64::MAX)).max().ok_or(Denial::CannotHandOut)?;
        end = end.min(longest);
        Ok(())
    };
    rests_on(&|g| g.has(Capability::ManagePeople) && g.role.may_hand_out().contains(&grant.role))?;
    for aufgabe in Aufgabe::ALL.into_iter().filter(|a| grant.role.works_in(*a, &grant.scope)) {
        for capability in Capability::ALL.into_iter().filter(|c| grant.leads_to(*c)) {
            rests_on(&|g| g.has(capability) && g.role.works_in(aufgabe, &g.scope))?;
        }
    }
    // what is added for one person goes before the switches of their Gruppe: so only who has it whatever is switched gives it
    for capability in grant.plus.iter().filter(|c| Capability::OF_A_TEAM.contains(c)) {
        rests_on(&|g| g.has(*capability) && (g.role != Role::Member || g.plus.contains(capability)))?;
    }
    end = end.min(grant.not_after.unwrap_or(u64::MAX));
    let given = Grant { not_after: (end != u64::MAX).then_some(end), ..grant };
    if given.is_sound() {
        Ok(given)
    } else {
        Err(Denial::CannotHandOut)
    }
}

/// May the caller hand out `role` at `scope`, as it comes?
pub fn may_grant(access: &AccessSet, now: u64, role: Role, scope: &Scope) -> Decision {
    hand_out(access, now, Grant::new(role, scope.clone())).map_or_else(Decision::Deny, |_| Decision::Allow)
}

/// The grant with which a guest joins `lauf`, by the link of somebody who works where it is (`resource`): whoever may start Läufe there and let others
/// in, whether or not they manage people. The guest gets no capability this person lacks there and stays no longer than they do, nor
/// than [`GUEST_MS`].
pub fn let_in(access: &AccessSet, now: u64, lauf: Scope, resource: &Resource) -> Result<Grant, Denial> {
    for action in [Action::StartRun, Action::LetIn] {
        if let Decision::Deny(denial) = decide(access, now, action, resource) {
            return Err(denial);
        }
    }
    let mut grant = Grant::new(Role::Guest, lauf);
    if !grant.is_sound() {
        return Err(Denial::RoleScopeMismatch);
    }
    let there = |g: &&Grant| covers(&g.scope, resource) && resource.aufgabe.is_none_or(|a| g.role.works_in(a, &g.scope));
    let longest = |c: Capability| access.active(now).filter(there).filter(|g| g.has(c)).map(|g| g.not_after.unwrap_or(u64::MAX)).max();
    let own = longest(Capability::StartRun).min(longest(Capability::LetIn)).unwrap_or(now);
    let mut end = own.min(now.saturating_add(GUEST_MS));
    for capability in Role::Guest.capabilities() {
        match longest(*capability) {
            Some(until) => end = end.min(until),
            // without these a guest is none
            None if matches!(capability, Capability::Read | Capability::Mark) => return Err(Denial::CannotHandOut),
            None => grant.minus.push(*capability),
        }
    }
    grant.not_after = Some(end);
    Ok(grant)
}

/// May the caller take this grant away, or change it? Whoever manages people there and may hand out its role; which capabilities it has does not matter,
/// for nothing is given.
pub fn may_take(access: &AccessSet, now: u64, grant: &Grant) -> Decision {
    let mut reason = Denial::OutOfScope;
    for own in access.active(now).filter(|g| contains(&g.scope, &grant.scope)) {
        if own.has(Capability::ManagePeople) && own.role.may_hand_out().contains(&grant.role) {
            return Decision::Allow;
        }
        reason = if own.has(Capability::ManagePeople) { Denial::CannotHandOut } else { Denial::MissingCapability };
    }
    Decision::Deny(reason)
}

/// May the caller put out whoever came to `scope` as `role` by a link, all at once, so that they join anew? Whoever may take each of them away one by one,
/// but never those who run the place.
pub fn may_put_out(access: &AccessSet, now: u64, role: Role, scope: &Scope) -> Decision {
    if matches!(role, Role::Owner | Role::Admin) {
        return Decision::Deny(Denial::CannotHandOut);
    }
    may_take(access, now, &Grant::new(role, scope.clone()))
}
