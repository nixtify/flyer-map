//! The only place where the rules ask for rights. Every question goes to `fm_rights::decide` with the `Resource` the thing really is (its task and
//! Gruppe as held, never as the device claims). There is no second rule set here, only two translations: from "this command on that thing" to a
//! question, and from the state to the rights that follow from it ([`effective`]).
use crate::{
    answer::{Reason, Why},
    blatt::BlattId,
    caller::Caller,
    clock::OpId,
    event::Event,
    ids::LaufId,
    limits::Limits,
    model::{Gebiet, Join, Lauf, LaufStatus},
    world::{Held, World},
};
use fm_rights::{decide, AccessSet, Action, AktionId, Aufgabe, Decision, Denial, GebietId, Grant, GruppeId, OrgId, Resource, Scope};

/// The grants of a caller that count in this state of the Aktion, plus those that follow from it. The guests of a Lauf are in while it lets them
/// ([`lets_guests_in`]). Whoever has taken a Gebiet over collects in it as a Helper
/// for as long as they hold it and still have the right that let them take it. Nothing is stored for this; giving the Gebiet back ends it.
pub fn effective(caller: &Caller, world: &World, org: &OrgId, aktion: &AktionId, now: u64) -> AccessSet {
    let counts = |g: &&Grant| match &g.scope {
        // (the id of a Lauf says nothing without its Aktion)
        Scope::Lauf { aktion: own, lauf, .. } => own == aktion && world.laeufe.get(lauf).is_some_and(lets_guests_in),
        _ => true,
    };
    let mut grants: Vec<Grant> = caller.access.grants.iter().filter(counts).cloned().collect();
    for g in world.gebiete.values().filter(|h| !h.deleted).map(|h| &h.value) {
        if g.collected.as_ref().is_some_and(|c| c.by == caller.principal) {
            let resource = Resource::gebiet(org, aktion, &g.id, Aufgabe::Einsammeln, g.einsammeln.as_ref());
            let scope = Scope::Gebiet { org: org.clone(), aktion: aktion.clone(), gebiet: g.id.clone() };
            let lets = |own: &&Grant| decide(&AccessSet::new(vec![(*own).clone()]), now, Action::Collect, &resource).is_allowed();
            grants.extend(caller.access.grants.iter().filter(lets).map(|own| own.taken_over(scope.clone())));
        }
    }
    AccessSet::new(grants)
}

/// A Lauf that is over, or its opener's alone, has no guests: their access ends with it, and is there again when it goes on.
pub fn lets_guests_in(lauf: &Lauf) -> bool {
    lauf.status == LaufStatus::Active && lauf.join != Join::Closed
}

/// How long after the end of a Lauf its guests may still hand in what they did in it (ms): two hours. (The number is the owner's, 2026-12-24.)
pub const LATE_MS: u64 = 2 * 60 * 60 * 1000;

/// The Läufe of this Aktion that let the caller in and ended a short while ago, with the grant. (One that was closed put its guests out on purpose.)
fn ended_lately<'a>(caller: &'a Caller, world: &'a World, aktion: &'a AktionId, now: u64) -> impl Iterator<Item = (&'a Grant, &'a Lauf, u64)> {
    caller.access.active(now).filter_map(move |grant| {
        let Scope::Lauf { aktion: own, lauf, .. } = &grant.scope else { return None };
        let lauf = world.laeufe.get(lauf).filter(|l| own == aktion && l.join != Join::Closed)?;
        let end = lauf.ended_at.filter(|end| now.saturating_sub(*end) <= LATE_MS)?;
        Some((grant, lauf, end))
    })
}

/// What one command, or one reader, is judged with.
pub struct Ctx<'a> {
    pub org: &'a OrgId,
    pub aktion: &'a AktionId,
    pub principal: &'a str,
    /// The effective access (see [`effective`]).
    pub access: AccessSet,
    /// The Läufe the caller is a guest of, and where they are.
    guest_of: Vec<(LaufId, BlattId)>,
    /// The caller hands in what they did in a Lauf that ended then ([`Ctx::handing_in`]).
    until: Option<u64>,
    pub now: u64,
    pub limits: &'a Limits,
}

pub(crate) fn why(denial: Denial) -> Why {
    match denial {
        Denial::NoGrant => Why::NoGrant,
        Denial::Expired => Why::Expired,
        Denial::OutOfScope => Why::OutOfScope,
        Denial::WrongAufgabe => Why::WrongArt,
        // the last two come from handing out roles, which is not a question asked here
        Denial::MissingCapability | Denial::RoleScopeMismatch | Denial::CannotHandOut => Why::MissingCapability,
    }
}

impl<'a> Ctx<'a> {
    pub fn new(org: &'a OrgId, aktion: &'a AktionId, caller: &'a Caller, world: &World, now: u64, limits: &'a Limits) -> Ctx<'a> {
        let access = effective(caller, world, org, aktion, now);
        let guest_of = access.active(now).filter_map(|g| match &g.scope {
            Scope::Lauf { lauf, .. } => world.laeufe.get(lauf).map(|l| (l.id.clone(), l.blatt.clone())),
            _ => None,
        });
        Ctx { org, aktion, principal: &caller.principal, guest_of: guest_of.collect(), until: None, access, now, limits }
    }
    /// The same caller handing something in for `blatt`: who could not do `action` there now, but was a guest of a Lauf there that ended a short while
    /// ago, has the rights of then, for what was done until then ([`Ctx::in_time`]). They read nothing with it: only a command is judged so.
    pub(crate) fn handing_in(mut self, caller: &Caller, world: &World, blatt: &BlattId, action: Action) -> Ctx<'a> {
        if world.gebiet(&blatt.gebiet).is_some_and(|g| self.may_in(action, g, blatt)) {
            return self;
        }
        for (grant, lauf, end) in ended_lately(caller, world, self.aktion, self.now).filter(|(_, lauf, _)| lauf.blatt == *blatt) {
            self.access.grants.push(grant.clone());
            self.guest_of.push((lauf.id.clone(), lauf.blatt.clone()));
            self.until = self.until.max(Some(end));
        }
        self
    }
    /// Whether something stamped `op` still counts for a caller who hands it in after the end of their Lauf.
    pub(crate) fn in_time(&self, op: &OpId) -> bool {
        self.until.is_none_or(|end| op.decode().is_some_and(|c| c.wall <= end))
    }
    /// May the caller send anything at all: whoever may come in, and for a while whoever could until their Lauf ended.
    pub fn may_send(&self, caller: &Caller, world: &World) -> bool {
        self.enter().is_ok() || ended_lately(caller, world, self.aktion, self.now).next().is_some()
    }
    pub fn aktion_resource(&self) -> Resource {
        Resource::aktion(self.org, self.aktion)
    }
    pub fn gruppe_resource(&self, id: &GruppeId) -> Resource {
        Resource::gruppe(self.org, self.aktion, id)
    }
    /// A Gebiet in one task, with the Gruppe it is given to for that.
    pub fn resource(&self, g: &Gebiet, aufgabe: Aufgabe) -> Resource {
        let here = |blatt: &BlattId| blatt.gebiet == g.id && g.aufgabe(blatt) == Some(aufgabe);
        let laeufe = self.guest_of.iter().filter(|(_, blatt)| here(blatt)).map(|(lauf, _)| lauf.clone()).collect();
        Resource { laeufe, ..Resource::gebiet(self.org, self.aktion, &g.id, aufgabe, g.zuteilung(aufgabe)) }
    }
    /// A Gebiet as such (its outline and name): what is asked in the task it was drawn for.
    pub fn gebiet_resource(&self, g: &Gebiet) -> Resource {
        self.resource(g, g.own())
    }
    pub fn decide(&self, action: Action, resource: &Resource) -> Decision {
        decide(&self.access, self.now, action, resource)
    }
    /// The question everything starts with: may the caller come into this Aktion at all?
    pub fn enter(&self) -> Result<(), Reason> {
        self.require(Action::Enter, &self.aktion_resource())
    }
    /// Does the caller know the Aktion as a whole (its Gruppen, who is there)? The guests of a Lauf do not.
    pub fn overview(&self) -> bool {
        self.decide(Action::Overview, &self.aktion_resource()).is_allowed()
    }
    /// May the caller be told that somebody is out with this Lauf (or with none)?
    pub fn meets(&self, lauf: Option<&LaufId>) -> bool {
        self.overview() || lauf.is_some_and(|lauf| self.guest_of.iter().any(|(own, _)| own == lauf))
    }
    /// Was the caller let into this Lauf, whether or not it is under way? Then what happens to it moves their rights.
    pub fn joined(&self, caller: &Caller, lauf: &LaufId) -> bool {
        let here = |g: &Grant| matches!(&g.scope, Scope::Lauf { aktion, lauf: own, .. } if aktion == self.aktion && own == lauf);
        caller.access.grants.iter().any(here)
    }
    pub fn require(&self, action: Action, resource: &Resource) -> Result<(), Reason> {
        match self.decide(action, resource) {
            Decision::Allow => Ok(()),
            Decision::Deny(denial) => Err(Reason::Forbidden { why: why(denial) }),
        }
    }
    pub fn may(&self, action: Action, g: &Gebiet) -> bool {
        self.decide(action, &self.gebiet_resource(g)).is_allowed()
    }
    /// The same question about one sheet of the Gebiet. (No to a sheet it does not have.)
    pub fn may_in(&self, action: Action, g: &Gebiet, blatt: &BlattId) -> bool {
        g.aufgabe(blatt).is_some_and(|aufgabe| self.decide(action, &self.resource(g, aufgabe)).is_allowed())
    }
    /// May the caller know of the Gebiet (see its outline)? Yes, if they work in any of its tasks.
    pub fn knows(&self, g: &Gebiet) -> bool {
        g.blaetter().iter().any(|(aufgabe, _)| self.decide(Action::Outline, &self.resource(g, *aufgabe)).is_allowed())
    }

    /// The Gebiet (also a deleted one), if the caller may know of it (may see its outline). Whoever may not gets the same answer as for a Gebiet
    /// that is not there, so that ids cannot be probed.
    pub fn visible<'w>(&self, world: &'w World, id: &GebietId) -> Result<&'w Held<Gebiet>, Reason> {
        crate::judge::validate::id(id.as_str())?;
        world.gebiete.get(id).filter(|held| self.knows(&held.value)).ok_or(Reason::NotFound)
    }

    /// The Gebiet a sheet belongs to and what a right in that task is asked about. A sheet the Gebiet does not have is not there.
    pub fn sheet<'w>(&self, world: &'w World, blatt: &BlattId) -> Result<(&'w Held<Gebiet>, Resource), Reason> {
        let held = self.visible(world, &blatt.gebiet)?;
        let aufgabe = held.value.aufgabe(blatt).ok_or(Reason::NotFound)?;
        Ok((held, self.resource(&held.value, aufgabe)))
    }

    /// May the caller be told of this event? Marks, notes and Läufe need the right to read their sheet, the outline of a Gebiet and who took
    /// it over need the right to see its outline, Gruppen the right to know the Aktion as a whole. Asked after the event is applied.
    pub fn sees(&self, world: &World, event: &Event) -> bool {
        let Some(id) = event.gebiet() else {
            return if matches!(event, Event::RahmenSet { .. }) { self.enter().is_ok() } else { self.overview() };
        };
        let Some(held) = world.gebiete.get(id) else { return false };
        let sheet = match event {
            Event::LaufSet { lauf, .. } | Event::LaufEnded { lauf } => Some(&lauf.blatt),
            _ => event.sheet(),
        };
        sheet.map_or_else(|| self.knows(&held.value), |blatt| self.may_in(Action::Read, &held.value, blatt))
    }
}
