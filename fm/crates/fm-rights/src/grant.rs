use crate::{Capability, Role, Scope};
use serde::{Deserialize, Serialize};

/// One right given to a person or guest: a role in a scope, for a while. The role is a template: single capabilities can be added and taken away for
/// this one person.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Grant {
    pub role: Role,
    pub scope: Scope,
    /// Milliseconds since the epoch; `None` = until revoked.
    pub not_after: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plus: Vec<Capability>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub minus: Vec<Capability>,
}

impl Grant {
    pub fn new(role: Role, scope: Scope) -> Grant {
        Grant { role, scope, not_after: None, plus: Vec::new(), minus: Vec::new() }
    }

    pub fn until(mut self, not_after: u64) -> Grant {
        self.not_after = Some(not_after);
        self
    }

    pub fn is_active(&self, now: u64) -> bool {
        self.not_after.is_none_or(|end| now < end)
    }

    /// Whether it gives this capability where it applies.
    pub fn has(&self, capability: Capability) -> bool {
        !self.minus.contains(&capability) && (self.plus.contains(&capability) || self.role.capabilities_at(self.scope.depth()).contains(&capability))
    }

    pub fn capabilities(&self) -> impl Iterator<Item = Capability> + '_ {
        Capability::ALL.into_iter().filter(|c| self.has(*c))
    }

    /// Whether it is one that can be given at all: the role fits the place, and an Owner is one without limits. (An Organisation whose only owner
    /// runs out, or may not manage people, would belong to nobody.)
    pub fn is_sound(&self) -> bool {
        let whole = self.not_after.is_none() && self.minus.is_empty();
        self.role.fits(&self.scope) && (self.role != Role::Owner || whole)
    }
}
