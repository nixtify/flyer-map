//! Läufe: shared outings in one Gebiet for one task. Several can run in the same Gebiet, also at once: a mark says which one it was made in, so
//! none counts the houses of another. The times come from the device that did it (it may have been offline), held between what the Lauf already
//! knows and the server's now.
use super::{validate, Judged};
use crate::{
    answer::Reason,
    command::{LaufIn, MarkIn},
    event::Event,
    ids::LaufId,
    limits::{MAX_PERSONS, MAX_RUN_CHANGES},
    model::{Join, Lauf, LaufStatus},
    regung::Regung,
    rights::{why, Ctx},
    uhr::{said_at, Change},
    world::World,
    BlattId,
};
use fm_rights::{let_in, Action, Aufgabe, Grant, Resource, Scope};

/// How long after its end a Lauf can be gone on with, and how far back a device may say it started one (ms): a day.
pub const RESUME_WITHIN_MS: u64 = 24 * 60 * 60 * 1000;

fn active(lauf: &Lauf) -> bool {
    lauf.status == LaufStatus::Active
}

/// What it takes to begin and to end one.
fn right(sonder: bool) -> Action {
    if sonder {
        Action::Sonderaenderung
    } else {
        Action::StartRun
    }
}

/// Its clock, its people and its guests are of an outing. A Sonderänderung has none: another one is begun instead.
fn outing(lauf: &Lauf) -> Result<(), Reason> {
    if lauf.sonder {
        Err(Reason::BadValue)
    } else {
        Ok(())
    }
}

/// May the caller be in this Lauf, as far as their rights go (`resource`: the place it is in)? They mark there, and not only as the guest of another
/// Lauf; a private one is for whoever opened it, was let in or runs the Aktion.
fn open_to(lauf: &Lauf, resource: &Resource, cx: &Ctx) -> Result<(), Reason> {
    let laeufe = resource.laeufe.iter().filter(|own| **own == lauf.id).cloned().collect();
    cx.require(Action::Mark, &Resource { laeufe, ..resource.clone() })?;
    if lauf.join == Join::Privat && !cx.invited(lauf) {
        return Err(Reason::Forbidden { why: crate::Why::NoGrant });
    }
    Ok(())
}

/// That a Gebiet of another Gruppe has a Lauf is no secret, unless it is private.
fn hidden(world: &World, cx: &Ctx, lauf: &Lauf) -> bool {
    lauf.join == Join::Privat && !cx.sees_lauf(world, lauf)
}

/// The Lauf and the place it is in, as the thing the right is asked about. A Lauf the caller may not know of is not there, nor is one in a Gebiet they may
/// not know of.
fn find<'w>(world: &'w World, cx: &Ctx, id: &LaufId) -> Result<(&'w Lauf, Resource), Reason> {
    validate::id(id.as_str())?;
    let lauf = world.laeufe.get(id).ok_or(Reason::NotFound)?;
    let (_, resource) = cx.sheet(world, &lauf.blatt)?;
    if hidden(world, cx, lauf) {
        return Err(Reason::NotFound);
    }
    Ok((lauf, resource))
}

/// Whether the caller may be in the Lauf, that is: tell the others they are out with it while they mark. It must be under way, the caller must
/// be allowed to mark in its Gebiet, and a private one is for those who were let in. The server asks this before it tells anyone; a device before it
/// offers to join.
pub fn may_join(world: &World, cx: &Ctx, id: &LaufId) -> Result<(), Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    if !active(lauf) {
        return Err(Reason::RunEnded);
    }
    open_to(lauf, &resource, cx)
}

/// The grant a guest joins the Lauf with, by a link of the caller's: while it is under way, from whoever may start one there ([`fm_rights::let_in`]) and be in
/// this one.
pub fn guest(world: &World, cx: &Ctx, id: &LaufId) -> Result<Grant, Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    outing(lauf)?;
    if !active(lauf) {
        return Err(Reason::RunEnded);
    }
    open_to(lauf, &resource, cx)?;
    let place = Scope::Lauf { org: cx.org.clone(), aktion: cx.aktion.clone(), lauf: id.clone() };
    let_in(&cx.access, cx.now, place, &resource).map_err(|denial| Reason::Forbidden { why: why(denial) })
}

/// May the caller add houses to an ended Lauf, and say how long that took? Whoever may start one there; while its task runs, as for any mark.
pub fn may_add(world: &World, cx: &Ctx, id: &LaufId) -> Result<(), Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    outing(lauf)?;
    if active(lauf) {
        return Err(Reason::RunActive);
    }
    open_to(lauf, &resource, cx)?;
    cx.require(Action::StartRun, &resource)
}

pub(super) fn estimate(world: &World, cx: &Ctx, id: &LaufId, ran: u64) -> Result<Judged, Reason> {
    may_add(world, cx, id)?;
    if ran > RESUME_WITHIN_MS {
        return Err(Reason::BadValue);
    }
    let lauf = &world.laeufe[id];
    if lauf.geschaetzt == ran {
        return Ok(Judged::unchanged());
    }
    Ok(Judged::one(set(Lauf { geschaetzt: ran, rev: lauf.rev + 1, ..lauf.clone() })))
}

/// The Lauf a mark in `blatt` was made in: one of this sheet, open to the caller. A phone that was offline brings the marks of a Lauf that is over, also
/// those made in the hours before it heard of the end; what is added later than that is added on purpose.
pub(super) fn of_mark(world: &World, cx: &Ctx, blatt: &BlattId, resource: &Resource, mark: &MarkIn) -> Result<LaufId, Reason> {
    let lauf =
        mark.lauf.as_ref().and_then(|id| world.laeufe.get(id)).filter(|lauf| lauf.blatt == *blatt && !hidden(world, cx, lauf)).ok_or(Reason::OhneLauf)?;
    let late = |by: u64| lauf.ended_at.is_some_and(|end| mark.op.decode().is_some_and(|c| c.wall > end.saturating_add(by)));
    if mark.nachtrag && late(0) {
        may_add(world, cx, &lauf.id)?;
    } else if late(RESUME_WITHIN_MS) {
        return Err(Reason::RunEnded);
    }
    open_to(lauf, resource, cx)?;
    Ok(lauf.id.clone())
}

/// The Lauf that begins, or goes on, at `at`: while its task runs. A phone that was offline may bring one from before the task came to rest; it ended
/// with the others then.
fn under_way(world: &World, resource: &Resource, at: u64, lauf: Lauf) -> Result<Lauf, Reason> {
    let aufgabe = resource.aufgabe.filter(|aufgabe| world.rahmen.takes(*aufgabe, at)).ok_or(Reason::AufgabeRuht)?;
    if world.rahmen.runs(aufgabe) {
        return Ok(Lauf { status: LaufStatus::Active, ended_at: None, ..lauf });
    }
    Ok(Lauf { status: LaufStatus::Ended, ended_at: Some(world.rahmen.aufgabe(aufgabe).seit), ..lauf })
}

fn room_for_one_more(world: &World, cx: &Ctx) -> Result<(), Reason> {
    if world.laeufe.values().filter(|l| active(l)).count() as u32 >= cx.limits.max_active_runs {
        return Err(Reason::LimitReached { limit: cx.limits.max_active_runs });
    }
    Ok(())
}

/// When a device says it happened: not before `earliest`, not after now. Without a word of it, now.
fn moment(at: Option<u64>, earliest: u64, cx: &Ctx) -> u64 {
    at.unwrap_or(cx.now).min(cx.now).max(earliest)
}

/// The Lauf with these changes, checked: the only way its clock is written.
fn with_changes(lauf: &Lauf, changes: Vec<Change>) -> Result<Lauf, Reason> {
    let (Some(first), Some(last)) = (changes.first(), changes.last()) else { return Err(Reason::BadValue) };
    if changes.iter().any(|c| c.persons > MAX_PERSONS) {
        return Err(Reason::BadValue);
    }
    if changes.len() > MAX_RUN_CHANGES {
        return Err(Reason::LimitReached { limit: MAX_RUN_CHANGES as u32 });
    }
    Ok(Lauf { started_at: first.at, persons: last.persons, rev: lauf.rev + 1, uhr: changes, ..lauf.clone() })
}

/// (Whether its guests come or go with it, [`crate::handle`] sees.)
fn set(lauf: Lauf) -> Event {
    Event::LaufSet { lauf, moved: false }
}

pub(super) fn start(world: &World, cx: &Ctx, input: &LaufIn) -> Result<Judged, Reason> {
    validate::id(input.id.as_str())?;
    let (held, resource) = cx.sheet(world, &input.blatt)?;
    cx.require(right(input.sonder), &resource)?;
    if input.sonder && resource.aufgabe != Some(Aufgabe::Verteilen) {
        return Err(Reason::WrongArt);
    }
    if held.deleted {
        return Err(Reason::Deleted);
    }
    if world.laeufe.contains_key(&input.id) {
        return Err(Reason::Exists);
    }
    room_for_one_more(world, cx)?;
    let at = moment(input.at, cx.now.saturating_sub(RESUME_WITHIN_MS), cx);
    let (persons, join) = if input.sonder { (1, Join::Privat) } else { (input.persons, input.join) };
    let lauf = Lauf {
        id: input.id.clone(),
        blatt: input.blatt.clone(),
        gruppe: resource.gruppe.clone(),
        persons,
        join,
        sonder: input.sonder,
        status: LaufStatus::Active,
        started_at: at,
        ended_at: None,
        uhr: Vec::new(),
        // whoever collects drives and carries for longer than an hour without a word
        regung: (resource.aufgabe == Some(Aufgabe::Verteilen)).then(|| Regung::new(at)),
        geschaetzt: 0,
        houses: 0,
        by: cx.principal.to_string(),
        rev: 0,
    };
    let lauf = with_changes(&lauf, vec![Change { at, persons, paused: false }])?;
    Ok(Judged::one(set(under_way(world, &resource, at, lauf)?)))
}

/// Has the Lauf ended by `at`, or so long ago that nothing more is said about it?
fn too_late(lauf: &Lauf, at: u64, cx: &Ctx) -> bool {
    lauf.ended_at.is_some_and(|end| at >= end || cx.now.saturating_sub(end) > RESUME_WITHIN_MS)
}

/// What to change of a running Lauf; what is absent stays.
#[derive(Clone, Copy)]
pub(super) struct Update {
    pub persons: Option<u16>,
    pub join: Option<Join>,
    pub paused: Option<bool>,
    pub at: Option<u64>,
}

/// A phone that was offline may still say what happened before the Lauf ended, within a day of its end.
pub(super) fn update(world: &World, cx: &Ctx, id: &LaufId, new: Update) -> Result<Judged, Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    if new.persons.is_some() {
        cx.require(Action::CountPersons, &resource)?;
    }
    if new.join.is_some() || new.paused.is_some() || new.persons.is_none() {
        cx.require(Action::StartRun, &resource)?;
    }
    outing(lauf)?;
    let at = moment(new.at, lauf.started_at, cx);
    if too_late(lauf, at, cx) {
        return Err(Reason::RunEnded);
    }
    let changes = said_at(lauf.changes(), at, new.persons, new.paused);
    let join = new.join.unwrap_or(lauf.join);
    // to pause or to go on is a sign of somebody, how many they are is not
    let woken = new.paused.is_some().then(|| signed(lauf, at)).flatten();
    if changes == lauf.changes() && join == lauf.join && woken.is_none() {
        return Ok(Judged::unchanged());
    }
    Ok(Judged::one(set(Lauf { join, ..with_changes(&woken.unwrap_or_else(|| lauf.clone()), changes)? })))
}

/// The Lauf with a sign of somebody at `at`, if that is news.
fn signed(lauf: &Lauf, at: u64) -> Option<Lauf> {
    let mut lauf = lauf.clone();
    lauf.sign(at).then_some(lauf)
}

/// The Lauf is over. Whoever changed its clock after `at` was still out then: it ends with the last change known, and never earlier.
/// Of two ends the earlier counts: a phone that was offline may bring it within a day of the later one.
pub(super) fn end(world: &World, cx: &Ctx, id: &LaufId, at: Option<u64>) -> Result<Judged, Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    cx.require(right(lauf.sonder), &resource)?;
    let last = lauf.changes().last().map_or(0, |c| c.at);
    // an end from before the Lauf was gone on with, or changed, is overtaken by the end it has
    let overtaken = !active(lauf) && at.is_some_and(|at| at < last);
    let at = moment(at, last, cx);
    if overtaken || too_late(lauf, at, cx) {
        return Err(Reason::RunEnded);
    }
    Ok(Judged::one(ended(lauf, at)))
}

/// (Its end is a sign too: within the hour somebody was there until then, and after a longer silence it is only the word that it is over.)
pub(crate) fn ended(lauf: &Lauf, at: u64) -> Event {
    let lauf = signed(lauf, at).unwrap_or_else(|| lauf.clone());
    Event::LaufEnded { lauf: Lauf { status: LaufStatus::Ended, ended_at: Some(at), rev: lauf.rev + 1, ..lauf } }
}

/// Every Lauf under way in these tasks ends now.
pub(super) fn end_all(world: &World, cx: &Ctx, tasks: &[Aufgabe]) -> Vec<Event> {
    let of = |l: &Lauf| world.gebiete.get(&l.blatt.gebiet).and_then(|h| h.value.aufgabe(&l.blatt));
    world.laeufe.values().filter(|l| active(l) && of(l).is_some_and(|a| tasks.contains(&a))).map(|l| ended(l, cx.now)).collect()
}

/// Go on with an ended Lauf: who may start one in its Gebiet, within a day of its end. The time in between was a pause.
pub(super) fn resume(world: &World, cx: &Ctx, id: &LaufId, at: Option<u64>) -> Result<Judged, Reason> {
    validate::id(id.as_str())?;
    let lauf = world.laeufe.get(id).filter(|l| cx.sees_lauf(world, l)).ok_or(Reason::NotFound)?;
    let (held, resource) = cx.sheet(world, &lauf.blatt)?;
    cx.require(Action::StartRun, &resource)?;
    outing(lauf)?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    let Some(ended_at) = lauf.ended_at else { return Err(Reason::RunActive) };
    // the device cannot say "long ago": then a Lauf of last year could be gone on with
    let at = moment(at, ended_at.max(cx.now.saturating_sub(RESUME_WITHIN_MS)), cx);
    if at - ended_at > RESUME_WITHIN_MS {
        return Err(Reason::RunEnded);
    }
    room_for_one_more(world, cx)?;
    let paused = said_at(lauf.changes(), ended_at, None, Some(true));
    let changes = said_at(paused, at, None, Some(false));
    let going = Lauf { ended_at: None, ..with_changes(lauf, changes)? };
    let going = signed(&going, at).unwrap_or(going);
    Ok(Judged::one(set(under_way(world, &resource, at, going)?)))
}

/// Put the times right afterwards (somebody forgot to stop the clock, or to say who left): the lead (and once it has ended, Members where that is switched on)
/// gives the whole clock anew,
/// and the one they saw: what somebody has said since is not lost unseen. It cannot begin more than a day before it was started. Which marks count stays as it was: they say themselves which Lauf they were made in.
pub(super) fn correct(world: &World, cx: &Ctx, id: &LaufId, seen: &[Change], changes: &[Change], ended_at: Option<u64>) -> Result<Judged, Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    cx.require(if active(lauf) { Action::ManageGroup } else { Action::EditEnded }, &resource)?;
    outing(lauf)?;
    if ended_at.is_some() == active(lauf) {
        return Err(if active(lauf) { Reason::RunActive } else { Reason::RunEnded });
    }
    // from here on it is as they say: nothing is taken off for a silence any more
    let regung = lauf.regung.is_some().then(|| Regung::new(ended_at.unwrap_or(cx.now)));
    if changes == lauf.clock(cx.now) && ended_at == lauf.ended_at {
        return Ok(Judged::unchanged());
    }
    if seen != lauf.changes() {
        return Err(Reason::RevMismatch { current: lauf.rev });
    }
    let begins = changes.first().is_some_and(|c| c.at >= lauf.started_at.saturating_sub(RESUME_WITHIN_MS));
    let in_order = changes.windows(2).all(|w| w[0].at < w[1].at);
    let ends_last = changes.last().is_some_and(|c| c.at <= ended_at.unwrap_or(cx.now));
    if !begins || !in_order || !ends_last || ended_at.is_some_and(|end| end > cx.now) {
        return Err(Reason::BadValue);
    }
    Ok(Judged::one(set(Lauf { ended_at, regung, ..with_changes(lauf, changes.to_vec())? })))
}
