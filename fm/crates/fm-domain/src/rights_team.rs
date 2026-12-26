//! What the Members of a Gruppe may do where its lead has switched it differently from the standard of the role. It follows from the state, like
//! everything in [`crate::rights`]: no grant is rewritten, and a switch holds for whoever joins later too.
use crate::world::World;
use fm_rights::{Aufgabe, Grant, GruppeId, Role, Scope};

/// The Gruppe a Member works for with this grant: their own, or the one that distributes in the Gebiet they were invited into.
fn gruppe<'a>(grant: &'a Grant, world: &'a World) -> Option<&'a GruppeId> {
    match (grant.role, &grant.scope) {
        (Role::Member, Scope::Gruppe { gruppe, .. }) => Some(gruppe),
        (Role::Member, Scope::Gebiet { gebiet, .. }) => world.gebiet(gebiet)?.zuteilung(Aufgabe::Verteilen),
        _ => None,
    }
}

/// The grant as the switches of its Gruppe leave it. (One of another Aktion opens nothing here, whatever becomes of it.)
pub(crate) fn as_switched(grant: &Grant, world: &World) -> Grant {
    gruppe(grant, world).and_then(|id| world.gruppe(id)).map_or_else(|| grant.clone(), |g| grant.switched(&g.schalter))
}
