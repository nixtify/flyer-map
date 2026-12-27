//! What the lead does with a Lauf as a whole: name it, take it back (and take that back), delete it.
use super::{
    lauf::{active, find, set},
    validate, Judged, No, J,
};
use crate::{answer::Reason, blatt::BlattId, event::Event, ids::LaufId, model::Lauf, rights::Ctx, state::Sheets, world::World};
use fm_rights::Action;

/// The Lauf, if the caller leads where it is.
fn led<'w>(world: &'w World, cx: &Ctx, id: &LaufId) -> Result<&'w Lauf, Reason> {
    let (lauf, resource) = find(world, cx, id)?;
    cx.require(Action::ManageGroup, &resource)?;
    Ok(lauf)
}

/// The same, once it is over: while people are out nobody takes it from under them.
fn over<'w>(world: &'w World, cx: &Ctx, id: &LaufId) -> Result<&'w Lauf, Reason> {
    let lauf = led(world, cx, id)?;
    if active(lauf) {
        return Err(Reason::RunActive);
    }
    Ok(lauf)
}

pub(super) fn rename(world: &World, cx: &Ctx, id: &LaufId, name: Option<&str>) -> Result<Judged, Reason> {
    let lauf = led(world, cx, id)?;
    let name = name.map(validate::name).transpose()?;
    if name == lauf.name {
        return Ok(Judged::unchanged());
    }
    Ok(Judged::one(set(Lauf { name, rev: lauf.rev + 1, ..lauf.clone() })))
}

/// Its sheet, and those its houses were handed to since. The server must hold all of them; a device judges ahead with those it has.
fn sheets_of(lauf: &Lauf, sheets: &impl Sheets) -> J<Vec<BlattId>> {
    let all: Vec<BlattId> = [&lauf.blatt].into_iter().chain(&lauf.auch).cloned().collect();
    match all.iter().find(|blatt| sheets.counts(blatt).is_none()) {
        Some(blatt) => Err(No::Sheet(blatt.clone())),
        None => Ok(all),
    }
}

/// One word about the Lauf in each sheet it has houses in, however many those are: every copy of the sheet knows what lies beneath its marks.
pub(super) fn withdraw(world: &World, sheets: &impl Sheets, cx: &Ctx, id: &LaufId, gilt: bool) -> J<Judged> {
    let lauf = over(world, cx, id)?;
    if gilt == lauf.zurueck.is_none() {
        return Ok(Judged::unchanged());
    }
    let rev = lauf.rev + 1;
    let mut events = vec![set(Lauf { zurueck: (!gilt).then_some(cx.now), rev, ..lauf.clone() })];
    events.extend(sheets_of(lauf, sheets)?.into_iter().map(|blatt| Event::LaufGilt { blatt, lauf: id.clone(), gilt, rev }));
    Ok(Judged { events, applied: 1, ..Judged::default() })
}

/// What becomes of its marks is part of the command, not read off the Lauf: who deletes it decides that, whatever somebody else switched meanwhile.
pub(super) fn remove(world: &World, sheets: &impl Sheets, cx: &Ctx, id: &LaufId, gilt: bool, ended_at: Option<u64>) -> J<Judged> {
    let lauf = over(world, cx, id)?;
    if lauf.ended_at != ended_at {
        return Err(Reason::RevMismatch { current: lauf.rev }.into());
    }
    let bis = lauf.ended_at.unwrap_or(cx.now);
    let word = |blatt| match gilt {
        true => Event::LaufGilt { blatt, lauf: id.clone(), gilt, rev: lauf.rev + 1 },
        false => Event::LaufVerworfen { blatt, lauf: id.clone(), bis },
    };
    let mut events = Vec::new();
    // (they count already: nothing to say about them)
    if !(gilt && lauf.zurueck.is_none()) {
        events.extend(sheets_of(lauf, sheets)?.into_iter().map(word));
    }
    events.push(Event::LaufRemoved { lauf: lauf.clone() });
    Ok(Judged { events, applied: 1, ..Judged::default() })
}
