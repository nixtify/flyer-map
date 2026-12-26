//! The only place where the rules ask for rights. Every question goes to `fm_rights::decide` with the `Resource` the thing really is (its task and
//! Gruppe as held, never as the device claims). There is no second rule set here, only two translations: from "this command on that thing" to a
//! question, and from the state to the rights that follow from it ([`effective`]).
use crate::{
    answer::{Reason, Why},
    blatt::BlattId,
    caller::Caller,
    clock::OpId,
    event::{Entry, Event},
    ids::LaufId,
    limits::Limits,
    mit,
    model::{Gebiet, Join, Lauf, LaufStatus},
    rights_team::as_switched,
    world::{Held, World},
};
use fm_rights::{decide, AccessSet, Action, AktionId, Aufgabe, Capability, Decision, Denial, GebietId, Grant, GruppeId, OrgId, Resource, Role, Scope};

/// The grants of a caller that count in this state of the Aktion, as the lead of their Gruppe has switched them, plus those that follow from it. The guests
/// of a Lauf are in while it lets them ([`lets_guests_in`]). Whoever collects along in a Gebiet works in it as a Helper for as long as they are at it and
/// still have the right that let them take it over ([`mit::grants`]). Nothing is stored for this.
pub fn effective(caller: &Caller, world: &World, org: &OrgId, aktion: &AktionId, now: u64) -> AccessSet {
    let counts = |g: &&Grant| match &g.scope {
        // (the id of a Lauf says nothing without its Aktion)
        Scope::Lauf { aktion: own, lauf, .. } => own == aktion && world.laeufe.get(lauf).is_some_and(lets_guests_in),
        _ => true,
    };
    let own: Vec<Grant> = caller.access.grants.iter().filter(counts).map(|g| as_switched(g, world)).collect();
    let mut grants = own.clone();
    grants.extend(mit::grants(&own, &caller.principal, world, org, aktion, now));
    let open = world.laeufe.values().filter(|l| l.join == Join::Alle && lets_guests_in(l));
    grants.extend(open.filter_map(|l| guest_from_the_aktion(caller, world, l, org, aktion, now)));
    AccessSet::new(grants)
}

/// A Lauf open to all Gruppen: whoever works in its task elsewhere in the Aktion is in it like a guest, with no capability they lack where they come from.
/// Whoever may mark there anyway needs nothing. What their Gruppe has switched off is missing there too, but does not decide whether they are in: no
/// switch changes what somebody sees.
fn guest_from_the_aktion(caller: &Caller, world: &World, lauf: &Lauf, org: &OrgId, aktion: &AktionId, now: u64) -> Option<Grant> {
    guest_there(caller, world, world.gebiet(&lauf.blatt.gebiet)?, lauf, org, aktion, now)
}

/// The same for the Gebiet as it is or was: also of one that was deleted.
fn guest_there(caller: &Caller, world: &World, gebiet: &Gebiet, lauf: &Lauf, org: &OrgId, aktion: &AktionId, now: u64) -> Option<Grant> {
    let aufgabe = gebiet.aufgabe(&lauf.blatt)?;
    let there = Resource::gebiet(org, aktion, &gebiet.id, aufgabe, gebiet.zuteilung(aufgabe));
    if decide(&caller.access, now, Action::Mark, &there).is_allowed() {
        return None;
    }
    let whole = Resource::aktion(org, aktion);
    let belongs = |own: &&Grant| decide(&AccessSet::new(vec![(*own).clone()]), now, Action::Overview, &whole).is_allowed();
    let works = |own: &&Grant| own.role.works_in(aufgabe, &own.scope) && own.has(Capability::Read) && own.has(Capability::Mark);
    // of several the one that lets them mark, else any: in which order they were given says nothing
    let own = caller.access.grants.iter().filter(belongs).filter(works).map(|g| as_switched(g, world)).max_by_key(|g| g.has(Capability::Mark))?;
    let mut grant = Grant::new(Role::Guest, Scope::Lauf { org: org.clone(), aktion: aktion.clone(), lauf: lauf.id.clone() });
    grant.minus = Role::Guest.capabilities().iter().copied().filter(|c| !own.has(*c)).collect();
    Some(grant)
}

/// A Lauf that is over, or its opener's alone, has no guests: their access ends with it, and is there again when it goes on.
pub fn lets_guests_in(lauf: &Lauf) -> bool {
    lauf.status == LaufStatus::Active
}

/// How long after the end of a Lauf its guests may still hand in what they did in it (ms): two hours. (The number is the owner's, 2026-12-24.)
pub const LATE_MS: u64 = 2 * 60 * 60 * 1000;

/// The same for whoever collected along (ms): a day. They are no guests: the right that let them take the Gebiet over still holds, and a day without
/// a network costs nobody their houses.
pub const SAMMELN_LATE_MS: u64 = 24 * 60 * 60 * 1000;

/// The Läufe of this Aktion that ended a short while ago and had the caller as a guest until then, with the grant and the end.
fn ended_lately<'a>(caller: &'a Caller, world: &'a World, org: &'a OrgId, aktion: &'a AktionId, now: u64) -> impl Iterator<Item = (Grant, &'a Lauf, u64)> {
    let lately = move |lauf: &Lauf| lauf.ended_at.filter(|end| now.saturating_sub(*end) <= LATE_MS);
    let let_in = caller.access.active(now).filter_map(move |grant| {
        let Scope::Lauf { aktion: own, lauf, .. } = &grant.scope else { return None };
        let lauf = world.laeufe.get(lauf).filter(|_| own == aktion)?;
        Some((grant.clone(), lauf, lately(lauf)?))
    });
    let open = world.laeufe.values().filter(|l| l.join == Join::Alle);
    let_in
        .chain(open.filter_map(move |l| {
            let end = lately(l)?;
            Some((guest_from_the_aktion(caller, world, l, org, aktion, now)?, l, end))
        }))
        .chain(mit::lately(caller.access.grants.iter().map(|g| as_switched(g, world)).collect(), &caller.principal, world, (org, aktion), now, SAMMELN_LATE_MS))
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
        for (grant, lauf, end) in ended_lately(caller, world, self.org, self.aktion, self.now).filter(|(_, lauf, _)| lauf.blatt == *blatt) {
            self.access.grants.push(grant);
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
        self.enter().is_ok() || ended_lately(caller, world, self.org, self.aktion, self.now).next().is_some()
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
    /// Is this Lauf the caller's to be in, though it is not open to the Gruppe: did they open it, were they let in, do they collect in it, or do they run the Aktion?
    pub(crate) fn invited(&self, lauf: &Lauf) -> bool {
        let guest = self.guest_of.iter().any(|(own, _)| *own == lauf.id);
        guest || lauf.by == self.principal || lauf.is_dabei(self.principal) || self.decide(Action::ManageAktion, &self.aktion_resource()).is_allowed()
    }
    /// Whoever collected in it knows of it also after leaving: how else would their device hear that they left?
    fn was_in(&self, lauf: &Lauf) -> bool {
        lauf.mit.iter().any(|m| m.wer == self.principal)
    }
    /// May the caller know of the Lauf, as it is in `lauf`? While it is under way whoever reads its sheet, unless it is private; once it has ended also
    /// whoever knows the Aktion and the Gebiet.
    pub fn sees_lauf(&self, world: &World, lauf: &Lauf) -> bool {
        let Some(held) = world.gebiete.get(&lauf.blatt.gebiet) else { return false };
        if lauf.status == LaufStatus::Ended && self.overview() && self.knows(&held.value) {
            return true;
        }
        self.may_in(Action::Read, &held.value, &lauf.blatt)
            && (lauf.status == LaufStatus::Ended || lauf.join != Join::Privat || self.invited(lauf) || self.was_in(lauf))
    }
    fn reads(&self, world: &World, blatt: &BlattId) -> bool {
        world.gebiete.get(&blatt.gebiet).is_some_and(|held| self.may_in(Action::Read, &held.value, blatt))
    }
    /// The Lauf as the caller may see it (asked when they may, [`Ctx::sees_lauf`]): who opened it and who collected along, from when until when, is for
    /// those who read its sheet. Everybody knows their own part.
    pub fn lauf_for(&self, world: &World, lauf: &Lauf) -> Lauf {
        let mut lauf = lauf.clone();
        if !self.reads(world, &lauf.blatt) {
            lauf.mit.retain(|m| m.wer == self.principal);
            self.unless_own(&mut lauf.by);
        }
        lauf
    }
    /// The entry as it is told to the caller, if they may be told of it ([`Ctx::sees`]). That a Lauf ended, or a Gebiet is done, is part of how far all
    /// are; who said so is not.
    pub fn told(&self, world: &World, entry: &Entry) -> Option<Entry> {
        if !self.sees(world, &entry.event) {
            return None;
        }
        let mut entry = entry.clone();
        let hidden = match &mut entry.event {
            Event::LaufSet { lauf, .. } | Event::LaufEnded { lauf } => {
                *lauf = self.lauf_for(world, lauf);
                !self.reads(world, &lauf.blatt)
            }
            Event::FertigSet { blatt, .. } => !self.reads(world, blatt),
            _ => false,
        };
        if hidden {
            self.unless_own(&mut entry.by);
        }
        Some(entry)
    }
    fn unless_own(&self, who: &mut String) {
        if who != self.principal {
            who.clear();
        }
    }
    /// May the caller be told how far this sheet is? Whoever may read it; and whoever knows the Aktion as a whole, of every Gebiet they know: the number
    /// is part of how far all are together, like the ended Läufe. Not which houses, and by whom.
    pub fn sees_progress(&self, world: &World, blatt: &BlattId) -> bool {
        let Some(g) = world.gebiet(&blatt.gebiet).filter(|g| g.aufgabe(blatt).is_some()) else { return false };
        self.may_in(Action::Read, g, blatt) || (self.overview() && self.knows(g))
    }
    /// Does the caller lose sight of something with this event, which they may not see (asked when [`Ctx::sees`] said no)? What their device holds of it
    /// must go.
    pub fn loses(&self, world: &World, event: &Event) -> bool {
        match event {
            Event::GebietSet { moved, .. } => *moved,
            // (of one that is new nobody holds anything; one that had ended was seen by whoever reads the sheet, also without the overview)
            Event::LaufSet { lauf, moved } => {
                let reads = || world.gebiet(&lauf.blatt.gebiet).is_some_and(|g| self.may_in(Action::Read, g, &lauf.blatt));
                *moved && lauf.rev > 1 && (self.overview() || reads())
            }
            _ => false,
        }
    }
    /// Does this event bring the caller, or take from them, all there is to see of the Gebiet of a Lauf? It does for those who are there only for that.
    pub fn comes_or_goes(&self, caller: &Caller, world: &World, event: &Event) -> bool {
        match event {
            Event::LaufSet { lauf, moved: true } | Event::LaufEnded { lauf } => {
                // (a Gebiet that is deleted takes its Läufe along)
                let gebiet = world.gebiete.get(&lauf.blatt.gebiet).map(|held| &held.value);
                let from_elsewhere = || gebiet.is_some_and(|g| guest_there(caller, world, g, lauf, self.org, self.aktion, self.now).is_some());
                self.joined(caller, &lauf.id) || (lauf.join == Join::Alle && from_elsewhere())
            }
            _ => false,
        }
    }
    pub fn require(&self, action: Action, resource: &Resource) -> Result<(), Reason> {
        match self.decide(action, resource) {
            Decision::Allow => Ok(()),
            Decision::Deny(denial) => Err(Reason::Forbidden { why: why(denial) }),
        }
    }
    /// Would whoever may take over what is free mark there? What lets them take it over must lead to that, not another of their grants.
    pub(crate) fn would_mark(&self, resource: &Resource) -> bool {
        let lets = |g: &&Grant| decide(&AccessSet::new(vec![(*g).clone()]), self.now, Action::Collect, resource).is_allowed();
        self.access.active(self.now).filter(lets).any(|g| g.leads_to(Capability::Mark))
    }
    /// Does the caller work there: mark, or start Läufe? The lead of a Gruppe can have switched off either.
    pub(crate) fn works(&self, resource: &Resource) -> Result<(), Reason> {
        self.require(Action::Mark, resource).or_else(|no| self.require(Action::StartRun, resource).map_err(|_| no))
    }
    pub fn may(&self, action: Action, g: &Gebiet) -> bool {
        self.decide(action, &self.gebiet_resource(g)).is_allowed()
    }
    /// The same question about one sheet of the Gebiet. (No to a sheet it does not have.)
    pub fn may_in(&self, action: Action, g: &Gebiet, blatt: &BlattId) -> bool {
        g.aufgabe(blatt).is_some_and(|aufgabe| self.decide(action, &self.resource(g, aufgabe)).is_allowed())
    }
    /// May the caller read what is written in this sheet?
    pub fn reads_notes(&self, g: &Gebiet, blatt: &BlattId) -> bool {
        self.may_in(Action::Read, g, blatt) && self.may_in(Action::ReadNotes, g, blatt)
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

    /// May the caller be told of this event? Marks and Läufe need the right to read their sheet, notes also the right to read notes there, the outline
    /// of a Gebiet and who took it over need the right to see its outline, Gruppen the right to know the Aktion as a whole. Asked after the event is
    /// applied.
    pub fn sees(&self, world: &World, event: &Event) -> bool {
        let Some(id) = event.gebiet() else {
            return if matches!(event, Event::RahmenSet { .. }) { self.enter().is_ok() } else { self.overview() };
        };
        let Some(held) = world.gebiete.get(id) else { return false };
        if matches!(event, Event::Collected { .. } | Event::Released { .. }) {
            // (long part of what a snapshot shows)
            return false;
        }
        if let Event::LaufSet { lauf, .. } | Event::LaufEnded { lauf } = event {
            return self.sees_lauf(world, lauf);
        }
        if let Event::FertigSet { blatt, .. } = event {
            // (it is part of how far the Gebiet is)
            return self.sees_progress(world, blatt);
        }
        if let Event::NoteSet { note } = event {
            return self.reads_notes(&held.value, &note.blatt);
        }
        event.sheet().map_or_else(|| self.knows(&held.value), |blatt| self.may_in(Action::Read, &held.value, blatt))
    }
}
