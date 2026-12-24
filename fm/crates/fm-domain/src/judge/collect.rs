//! Collecting in a Gebiet together. Taking one over starts a Lauf, or joins the one that is under way there: no one has to let anybody in. Leaving
//! gives back what is one's own; the Gebiet is free when the last has left. What was marked stays.
use super::{
    geometry::children,
    lauf::{begin, ended, moment, set, with_changes},
    validate, Judged,
};
use crate::{
    answer::Reason,
    command::{CollectIn, LaufIn},
    event::Event,
    limits::{MAX_MIT, MAX_PERSONS},
    mit::Mitwirkend,
    model::{Join, Lauf, LaufStatus},
    rights::Ctx,
    uhr::said_at,
    world::World,
};
use fm_rights::{Action, Aufgabe, GebietId, Resource};

/// One Gebiet at a time: anybody can scan the poster, and nobody shall hold the whole town. Whoever runs the Aktion may.
pub(super) fn not_elsewhere(world: &World, cx: &Ctx, here: Option<&Lauf>) -> Result<(), Reason> {
    let elsewhere = world.laeufe.values().any(|l| l.is_dabei(cx.principal) && here.is_none_or(|here| here.id != l.id));
    if elsewhere && cx.require(Action::ManageAktion, &cx.aktion_resource()).is_err() {
        return Err(Reason::Elsewhere);
    }
    Ok(())
}

/// Take the Gebiet over, or join whoever did. Two who did so without a network are together in the Lauf that was there first.
pub(super) fn take(world: &World, cx: &Ctx, input: &CollectIn) -> Result<Judged, Reason> {
    validate::id(input.lauf.as_str())?;
    let held = cx.visible(world, &input.gebiet)?;
    let gebiet = &held.value;
    let blatt = gebiet.blatt(Aufgabe::Einsammeln).ok_or(Reason::NotFound)?;
    let resource = cx.resource(gebiet, Aufgabe::Einsammeln);
    cx.require(Action::Collect, &resource)?;
    // to take a Gebiet over never shows anything new: whoever collects there sees it before, and still when they have left (as a guest they would not)
    cx.require(Action::Read, &Resource { laeufe: Vec::new(), ..resource.clone() })?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    // what is given to a Gruppe is collected by those who work there anyway
    if gebiet.einsammeln.is_some() && cx.require(Action::StartRun, &resource).is_err() {
        return Err(Reason::NotFree);
    }
    if children(world, &gebiet.id).next().is_some() {
        return Err(Reason::NotLeaf);
    }
    let personen = input.persons.clamp(1, MAX_PERSONS);
    let running = world.laeufe.values().filter(|l| l.status == LaufStatus::Active && l.blatt == blatt);
    let open = running.filter(|l| l.join != Join::Privat || cx.invited(l)).min_by_key(|l| (l.started_at, &l.id));
    match open {
        Some(lauf) => join(world, cx, lauf, personen, input.at),
        None => begin(world, cx, &LaufIn { id: input.lauf.clone(), blatt, persons: personen, join: Join::Team, at: input.at }, &resource),
    }
}

fn join(world: &World, cx: &Ctx, lauf: &Lauf, personen: u16, at: Option<u64>) -> Result<Judged, Reason> {
    if lauf.is_dabei(cx.principal) {
        return Ok(Judged::unchanged());
    }
    not_elsewhere(world, cx, Some(lauf))?;
    let at = moment(at, lauf.started_at, cx);
    let mut lauf = counted(lauf, lauf.persons.saturating_add(personen).min(MAX_PERSONS), at);
    let full = lauf.mit.len() >= MAX_MIT;
    match lauf.mit.iter_mut().find(|m| m.wer == cx.principal) {
        Some(back) => (back.personen, back.bis) = (personen, None),
        None if full => return Err(Reason::LimitReached { limit: MAX_MIT as u32 }),
        None => lauf.mit.push(Mitwirkend { wer: cx.principal.to_string(), personen, seit: at, bis: None }),
    }
    Ok(Judged::one(set(lauf)))
}

/// The Lauf with so many people from `at` on. When its clock is full it goes on with the number it has: nobody is kept from coming or leaving by that.
fn counted(lauf: &Lauf, persons: u16, at: u64) -> Lauf {
    with_changes(lauf, said_at(lauf.changes(), at, Some(persons), None)).unwrap_or_else(|_| Lauf { rev: lauf.rev + 1, ..lauf.clone() })
}

/// Leave the Gebiet: only for oneself.
pub(super) fn leave(world: &World, cx: &Ctx, id: &GebietId, at: Option<u64>) -> Result<Judged, Reason> {
    cx.visible(world, id)?;
    let Some(lauf) = world.laeufe.values().find(|l| l.blatt.gebiet == *id && l.is_dabei(cx.principal)) else { return Err(Reason::NotCollected) };
    Ok(Judged::one(left(lauf, cx.principal, at, cx)))
}

fn left(lauf: &Lauf, who: &str, at: Option<u64>, cx: &Ctx) -> Event {
    let others = lauf.dabei().filter(|m| m.wer != who).count();
    if others == 0 {
        return ended(lauf, moment(at, lauf.last_known(), cx));
    }
    let mine = lauf.dabei().find(|m| m.wer == who);
    let (seit, personen) = mine.map_or((lauf.started_at, 0), |m| (m.seit, m.personen));
    let at = moment(at, seit, cx);
    let stay = u16::try_from(others).unwrap_or(MAX_PERSONS);
    let mut lauf = counted(lauf, lauf.persons.saturating_sub(personen).max(stay), at);
    for one in lauf.mit.iter_mut().filter(|m| m.wer == who) {
        one.bis = Some(at);
    }
    set(lauf)
}
