//! Collecting in a Gebiet together. Taking one over starts a Lauf, or joins the one that is under way there: no one has to let anybody in. Leaving
//! gives back what is one's own; the Gebiet is free when the last has left. What was marked stays.
use super::{
    geometry::children,
    lauf::{begin, ended, moment, set, too_late, with_changes, RESUME_WITHIN_MS},
    validate, Judged,
};
use crate::{
    answer::{Reason, Why},
    command::{CollectIn, LaufIn},
    limits::{MAX_MIT, MAX_PERSONS},
    mit::Mitwirkend,
    model::{Join, Lauf, LaufStatus},
    rights::Ctx,
    uhr::moved_at,
    world::World,
};
use fm_rights::{Action, Aufgabe, GebietId, LaufId, Resource};

/// One Gebiet at a time: anybody can scan the poster, and nobody shall hold the whole town. Whoever runs the Aktion may.
pub(super) fn not_elsewhere(world: &World, cx: &Ctx, here: Option<&Lauf>) -> Result<(), Reason> {
    let elsewhere = world.laeufe.values().any(|l| l.is_dabei(cx.principal) && here.is_none_or(|here| here.id != l.id));
    if elsewhere && cx.require(Action::ManageAktion, &cx.aktion_resource()).is_err() {
        return Err(Reason::Elsewhere);
    }
    Ok(())
}

/// What is given to a Gruppe is collected by those who work there anyway.
pub(super) fn free(cx: &Ctx, resource: &Resource) -> Result<(), Reason> {
    if resource.gruppe.is_some() && cx.works(resource).is_err() {
        return Err(Reason::NotFree);
    }
    Ok(())
}

/// The right to take over what `resource` says.
fn right(cx: &Ctx, resource: &Resource) -> Result<(), Reason> {
    cx.require(Action::Collect, resource)?;
    // to take a Gebiet over never shows anything new: whoever collects there sees it before, and still when they have left (as a guest they would not)
    cx.require(Action::Read, &Resource { laeufe: Vec::new(), ..resource.clone() })
}

/// It is not another Gruppe's, and the caller could do something in it.
fn to_be_had(cx: &Ctx, resource: &Resource) -> Result<(), Reason> {
    free(cx, resource)?;
    // (whose lead has switched marking off would hold it and could do nothing in it)
    if resource.gruppe.is_none() && !cx.would_mark(resource) {
        return Err(Reason::Forbidden { why: Why::MissingCapability });
    }
    Ok(())
}

/// Is taking over something for the caller at all: a Gebiet for collecting only that no Gruppe is given (whether or not there is one yet), or one
/// that is there. For what the app explains, not for what it does.
pub fn takes_over(world: &World, cx: &Ctx) -> bool {
    let may = |resource: &Resource| right(cx, resource).and_then(|()| to_be_had(cx, resource)).is_ok();
    let any = Resource::gebiet(cx.org, cx.aktion, &GebietId::new("any"), Aufgabe::Einsammeln, None);
    may(&any) || world.gebiete.values().any(|held| !held.deleted && held.value.own() == Aufgabe::Einsammeln && may(&cx.gebiet_resource(&held.value)))
}

/// Take the Gebiet over, or join whoever did. Two who did so without a network are together in the Lauf that was there first.
pub(super) fn take(world: &World, cx: &Ctx, input: &CollectIn) -> Result<Judged, Reason> {
    // (what a phone kept from before a Lauf began with it has no name for one)
    let id = if input.lauf.as_str().is_empty() { LaufId::new(format!("{}-{:x}", input.gebiet, cx.now)) } else { input.lauf.clone() };
    validate::id(id.as_str())?;
    let held = cx.visible(world, &input.gebiet)?;
    let gebiet = &held.value;
    let blatt = gebiet.blatt(Aufgabe::Einsammeln).ok_or(Reason::NotFound)?;
    let resource = cx.resource(gebiet, Aufgabe::Einsammeln);
    right(cx, &resource)?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    to_be_had(cx, &resource)?;
    if children(world, &gebiet.id).next().is_some() {
        return Err(Reason::NotLeaf);
    }
    let personen = input.persons.clamp(1, MAX_PERSONS);
    let running = world.laeufe.values().filter(|l| l.status == LaufStatus::Active && l.blatt == blatt);
    let open = running.filter(|l| l.join != Join::Privat || cx.invited(l)).min_by_key(|l| (l.started_at, &l.id));
    match open {
        Some(lauf) => join(world, cx, lauf, personen, input.at),
        // in what is given to their Gruppe Members begin what their lead lets them begin; what is given to none is there to be taken
        None if resource.gruppe.is_some() && cx.require(Action::StartRun, &resource).is_err() => Err(Reason::Forbidden { why: Why::MissingCapability }),
        None => begin(world, cx, &LaufIn { id, blatt, persons: personen, join: Join::Team, sonder: false, at: input.at }, &resource),
    }
}

fn join(world: &World, cx: &Ctx, lauf: &Lauf, personen: u16, at: Option<u64>) -> Result<Judged, Reason> {
    if lauf.is_dabei(cx.principal) {
        return Ok(Judged::unchanged());
    }
    not_elsewhere(world, cx, Some(lauf))?;
    let before = lauf.mit.iter().find(|m| m.wer == cx.principal);
    // whoever was there first, and is heard of late, moves the beginning
    let at = moment(at, before.and_then(|m| m.bis).unwrap_or(cx.now.saturating_sub(RESUME_WITHIN_MS)), cx);
    let mut lauf = counted(lauf, i32::from(personen), at);
    let full = lauf.mit.len() >= MAX_MIT;
    match lauf.mit.iter_mut().find(|m| m.wer == cx.principal) {
        Some(back) => (back.personen, back.bis) = (personen, None),
        None if full => return Err(Reason::LimitReached { limit: MAX_MIT as u32 }),
        None => lauf.mit.push(Mitwirkend::new(cx.principal, personen, at)),
    }
    Ok(Judged::one(set(lauf)))
}

/// The Lauf with so many people more or fewer from `at` on. When its clock is full it goes on with the number it has: nobody is kept from coming or
/// leaving by that.
pub(super) fn counted(lauf: &Lauf, by: i32, at: u64) -> Lauf {
    with_changes(lauf, moved_at(lauf.changes(), at, by)).unwrap_or_else(|_| Lauf { rev: lauf.rev + 1, ..lauf.clone() })
}

/// The Lauf with `persons` people in all from `at` on, said by one of those at it: the difference are their own, and go with them. It is the
/// difference to how many there were then: whoever came since, while their phone had no network, is not theirs. None when that is nothing new.
pub(super) fn recounted(lauf: &Lauf, who: &str, persons: u16, at: u64) -> Option<Lauf> {
    let mut lauf = lauf.clone();
    let changes = lauf.changes();
    let mine = lauf.mit.iter_mut().find(|m| m.wer == who)?;
    let at = at.max(mine.seit);
    let all = changes.iter().rev().find(|c| c.at <= at).map(|c| i32::from(c.persons))?;
    let own = i32::from(mine.personen);
    let now = (own + i32::from(persons) - all).clamp(1, i32::from(MAX_PERSONS));
    mine.personen = now as u16;
    (now != own).then(|| counted(&lauf, now - own, at))
}

/// Leave the Gebiet: only for oneself. A phone without a network may say it after the Lauf ended: then they had not stayed until its end.
pub(super) fn leave(world: &World, cx: &Ctx, id: &GebietId, at: Option<u64>) -> Result<Judged, Reason> {
    cx.visible(world, id)?;
    let here = || world.laeufe.values().filter(|l| l.blatt.gebiet == *id);
    let said = moment(at, 0, cx);
    let heard_late = || here().filter(|l| l.stayed(cx.principal) && !too_late(l, said, cx)).max_by_key(|l| l.ended_at);
    let lauf = here().find(|l| l.is_dabei(cx.principal)).or_else(heard_late).ok_or(Reason::NotCollected)?;
    let mine = lauf.mit.iter().find(|m| m.wer == cx.principal).ok_or(Reason::NotCollected)?;
    let at = said.max(mine.seit);
    let others = lauf.mit.iter().filter(|m| m.wer != cx.principal && (m.bis.is_none() || m.blieb)).count();
    if others == 0 && at >= lauf.last_known() {
        return Ok(Judged::one(ended(lauf, at)));
    }
    let mut lauf = counted(lauf, -i32::from(mine.personen), at);
    for one in lauf.mit.iter_mut().filter(|m| m.wer == cx.principal) {
        (one.bis, one.blieb) = (Some(at), false);
    }
    // (the last to be heard of need not be the last who was there)
    let known = lauf.last_known();
    Ok(Judged::one(if others == 0 { ended(&lauf, known) } else { set(lauf) }))
}
