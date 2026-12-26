//! Who collects along. Whoever takes a Gebiet over to collect in it, or joins those who did, stands in the Lauf ([`Lauf::mit`]) and works in the
//! Gebiet for as long as they do: nothing is granted for it, and leaving ends it.
use crate::{
    model::{Lauf, LaufStatus},
    world::World,
};
use fm_rights::{decide, AccessSet, Action, AktionId, Aufgabe, Capability, GebietId, Grant, OrgId, Resource, Scope};
use serde::{Deserialize, Serialize};

/// One who collects along, once per Lauf: whoever comes back is the same one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mitwirkend {
    pub wer: String,
    /// How many people came with this device.
    pub personen: u16,
    pub seit: u64,
    /// Until when; absent while they are at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bis: Option<u64>,
    /// They did not leave, the Lauf ended: if it goes on, so do they.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blieb: bool,
}

impl Mitwirkend {
    pub(crate) fn new(wer: &str, personen: u16, seit: u64) -> Mitwirkend {
        Mitwirkend { wer: wer.to_string(), personen, seit, bis: None, blieb: false }
    }
}

impl Lauf {
    /// Those who are at it now.
    pub fn dabei(&self) -> impl Iterator<Item = &Mitwirkend> {
        self.mit.iter().filter(|m| self.status == LaufStatus::Active && m.bis.is_none())
    }

    pub fn is_dabei(&self, who: &str) -> bool {
        self.dabei().any(|m| m.wer == who)
    }

    /// May `who` say how many people are out? Where people collect together only they know.
    pub fn is_counted_by(&self, who: &str) -> bool {
        self.mit.is_empty() || self.is_dabei(who)
    }

    /// Whether `who` was at it at that moment, as far as the Lauf knows. (One who came back was never away: only the last leaving is kept.)
    pub(crate) fn was_dabei(&self, who: &str, at: u64) -> bool {
        self.mit.iter().any(|m| m.wer == who && m.seit <= at && m.bis.is_none_or(|bis| at <= bis))
    }

    /// The latest moment the Lauf knows of: the last change of its clock, or the last who came, or left before its end. It cannot have ended before.
    pub(crate) fn last_known(&self) -> u64 {
        let clock = self.changes().last().map_or(self.started_at, |c| c.at);
        self.mit.iter().map(|m| m.bis.filter(|_| !m.blieb).unwrap_or(m.seit)).fold(clock, u64::max)
    }

    /// Did `who` stay until it ended?
    pub(crate) fn stayed(&self, who: &str) -> bool {
        self.mit.iter().any(|m| m.wer == who && m.blieb)
    }

    /// It ends at `end` (or did after all): those at it until its end leave with it, and nobody was at it for longer.
    pub(crate) fn ends_at(&mut self, end: u64) {
        for one in &mut self.mit {
            one.blieb |= one.bis.is_none();
            one.seit = one.seit.min(end);
            one.bis = Some(one.bis.filter(|_| !one.blieb).map_or(end, |bis| bis.min(end)));
        }
        self.ended_at = Some(end);
    }
}

impl World {
    /// The Lauf in which `who` collects now, if there is one. (Whoever runs the Aktion can be in several: then the one they came to last.)
    pub fn sammelt(&self, who: &str) -> Option<&Lauf> {
        self.laeufe.values().filter_map(|l| Some((l, l.dabei().find(|m| m.wer == who)?.seit))).max_by_key(|(_, seit)| *seit).map(|(l, _)| l)
    }
}

/// The right to collect in the Gebiet of `lauf`, as it follows from the caller's own grants that let them take it over: as a Helper there. Whoever may
/// mark there anyway needs nothing, and whoever may not read there (any more) gets nothing.
fn there(grants: &[Grant], world: &World, lauf: &Lauf, org: &OrgId, aktion: &AktionId, now: u64) -> Vec<Grant> {
    let id: &GebietId = &lauf.blatt.gebiet;
    let Some(gebiet) = world.gebiet(id).filter(|g| g.aufgabe(&lauf.blatt) == Some(Aufgabe::Einsammeln)) else { return Vec::new() };
    let resource = Resource::gebiet(org, aktion, id, Aufgabe::Einsammeln, gebiet.einsammeln.as_ref());
    let scope = Scope::Gebiet { org: org.clone(), aktion: aktion.clone(), gebiet: id.clone() };
    let own = AccessSet::new(grants.to_vec());
    let may = |action| decide(&own, now, action, &resource).is_allowed();
    if may(Action::Mark) || !may(Action::Read) {
        return Vec::new();
    }
    let lets = |own: &&Grant| decide(&AccessSet::new(vec![(*own).clone()]), now, Action::Collect, &resource).is_allowed();
    // (whom marking was taken from gets nothing by it: as a Helper they would only see the outlines the Helpers see)
    grants.iter().filter(lets).map(|own| own.taken_over(scope.clone())).filter(|grant| grant.has(Capability::Mark)).collect()
}

/// The grants that follow from collecting along.
pub(crate) fn grants(own: &[Grant], who: &str, world: &World, org: &OrgId, aktion: &AktionId, now: u64) -> Vec<Grant> {
    world.laeufe.values().filter(|l| l.is_dabei(who)).flat_map(|l| there(own, world, l, org, aktion, now)).collect()
}

/// The same of those who left, or whose Lauf ended, not longer than `within` ago: with the Lauf and until when they were at it.
pub(crate) fn lately<'a>(
    own: Vec<Grant>,
    who: &'a str,
    world: &'a World,
    (org, aktion): (&'a OrgId, &'a AktionId),
    now: u64,
    within: u64,
) -> impl Iterator<Item = (Grant, &'a Lauf, u64)> {
    let left = move |l: &'a Lauf| l.mit.iter().find(|m| m.wer == who)?.bis.filter(|bis| now.saturating_sub(*bis) <= within).map(|bis| (l, bis));
    world.laeufe.values().filter_map(left).flat_map(move |(l, bis)| there(&own, world, l, org, aktion, now).into_iter().map(move |g| (g, l, bis)))
}
