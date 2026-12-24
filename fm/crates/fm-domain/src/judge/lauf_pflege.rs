//! What the lead does with a Lauf as a whole: name it, take it back (and take that back), delete it.
use super::{
    lauf::{active, find, set},
    sheet, validate, Judged, J,
};
use crate::{answer::Reason, event::Event, ids::LaufId, model::Lauf, rights::Ctx, state::Sheets, world::World};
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

/// One word about the Lauf, however many houses it had: every copy of the sheet knows what lies beneath its marks. Those that were handed to another
/// Gebiet since are not in this sheet and stay as they are.
pub(super) fn withdraw(world: &World, sheets: &impl Sheets, cx: &Ctx, id: &LaufId, gilt: bool) -> J<Judged> {
    let lauf = over(world, cx, id)?;
    if world.gebiet(&lauf.blatt.gebiet).is_none() {
        return Err(Reason::Deleted.into());
    }
    if gilt == lauf.zurueck.is_none() {
        return Ok(Judged::unchanged());
    }
    sheet(sheets, &lauf.blatt)?;
    let rev = lauf.rev + 1;
    let word = Event::LaufGilt { blatt: lauf.blatt.clone(), lauf: id.clone(), gilt, rev };
    let zurueck = (!gilt).then_some(cx.now);
    Ok(Judged { events: vec![set(Lauf { zurueck, rev, ..lauf.clone() }), word], applied: 1, ..Judged::default() })
}

pub(super) fn remove(world: &World, sheets: &impl Sheets, cx: &Ctx, id: &LaufId, base_rev: u64) -> J<Judged> {
    let lauf = over(world, cx, id)?;
    if lauf.rev != base_rev {
        return Err(Reason::RevMismatch { current: lauf.rev }.into());
    }
    let mut events = Vec::new();
    if lauf.zurueck.is_some() {
        sheet(sheets, &lauf.blatt)?;
        events.push(Event::LaufVerworfen { blatt: lauf.blatt.clone(), lauf: id.clone(), by: None });
    }
    events.push(Event::LaufRemoved { lauf: lauf.clone() });
    Ok(Judged { events, applied: 1, ..Judged::default() })
}
