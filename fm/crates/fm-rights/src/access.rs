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
    }
}

/// Is `inner` the same place as `outer` or inside it? (A Gebiet is never known to be inside a Gruppe from the scopes alone.)
fn contains(outer: &Scope, inner: &Scope) -> bool {
    if outer.org() != inner.org() {
        return false;
    }
    match (outer, inner) {
        (Scope::Organisation { .. }, _) => true,
        (Scope::Aktion { aktion, .. }, other) => other.aktion() == Some(aktion),
        (a @ Scope::Gruppe { .. }, b @ Scope::Gruppe { .. }) | (a @ Scope::Gebiet { .. }, b @ Scope::Gebiet { .. }) => a == b,
        _ => false,
    }
}

/// Does the grant touch this Aktion at all (any scope on the way down to it, or the Organisation above it)?
fn touches(scope: &Scope, org: &OrgId, aktion: &AktionId) -> bool {
    scope.org() == org && scope.aktion().is_none_or(|a| a == aktion)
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
        Action::Outline => {
            let Some(aktion) = resource.aktion.as_ref() else { return Decision::Deny(Denial::OutOfScope) };
            let mut seen = false;
            for g in active.iter().filter(|g| touches(&g.scope, &resource.org, aktion)) {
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
            for g in active.iter().filter(|g| covers(&g.scope, resource)) {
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
    let mut end = u64::MAX;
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

/// May the caller take this grant away, or change it? Whoever may hand out its role there; what was added to it by somebody with more rights does
/// not protect it.
pub fn may_take(access: &AccessSet, now: u64, grant: &Grant) -> Decision {
    may_grant(access, now, grant.role, &grant.scope)
}
