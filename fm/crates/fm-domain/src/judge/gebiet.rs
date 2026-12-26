//! Gebiete: drawing, changing, giving to Gruppen, deleting. What it is for (`Art`) and a sub-area's main area never change after creation. Deleting keeps
//! the Gebiet as a tombstone and its marks and notes as orphans, which the answer counts; removing them is a command of its own (`Cleanup`).
use super::{geometry, validate, Judged, No, J};
use crate::{
    answer::Reason,
    blatt::BlattId,
    command::GebietIn,
    event::Event,
    map::{cells_of, is_name, MapPins, MAX_PINS},
    model::{Art, Counts, Gebiet, LaufStatus},
    rights::Ctx,
    state::Sheets,
    world::World,
};
use fm_rights::{Action, Aufgabe, GebietId};

/// To give a Gebiet to a Gruppe (or take it from one) for a task: the right to draw there, a Gebiet that is worked in that task, a Gruppe that is
/// there.
fn check_zuteilung(world: &World, cx: &Ctx, gebiet: &Gebiet, aufgabe: Aufgabe) -> Result<(), Reason> {
    cx.require(Action::DrawArea, &cx.resource(gebiet, aufgabe))?;
    let Some(gruppe) = gebiet.zuteilung(aufgabe) else { return Ok(()) };
    validate::id(gruppe.as_str())?;
    if gebiet.blatt(aufgabe).is_none() {
        return Err(Reason::WrongArt);
    }
    world.gruppe(gruppe).map(|_| ()).ok_or(Reason::BadParent)
}

/// Only Abholen has a main area. Returns it. Parts are drawn by who may draw the main area: they decide whether it can still be deleted or taken over
/// as a whole. One the caller may not know of is answered like one that is not there.
fn main_area<'w>(world: &'w World, cx: &Ctx, art: Art, parent: Option<&GebietId>) -> Result<Option<&'w Gebiet>, Reason> {
    let Some(id) = parent else { return Ok(None) };
    validate::id(id.as_str())?;
    if art != Art::Abholen {
        return Err(Reason::WrongArt);
    }
    let Ok(held) = cx.visible(world, id) else { return Err(Reason::BadParent) };
    cx.require(Action::DrawArea, &cx.gebiet_resource(&held.value))?;
    // a main area that is there, not itself a sub-area, and not taken over (adding parts to it would change what the Helper took)
    match world.gebiet(id) {
        Some(main) if main.art == Art::Abholen && main.parent.is_none() => {
            if world.is_under_way(&BlattId::own(id)) {
                return Err(Reason::InUse);
            }
            if world.fertig.contains_key(&BlattId::own(id)) {
                return Err(Reason::GebietFertig);
            }
            Ok(Some(main))
        }
        _ => Err(Reason::BadParent),
    }
}

pub(super) fn upsert(world: &World, cx: &Ctx, input: &GebietIn) -> Result<Judged, Reason> {
    validate::id(input.id.as_str())?;
    let name = validate::name(&input.name)?;
    let ring = validate::ring(&input.ring)?;
    let new = Gebiet {
        id: input.id.clone(),
        art: input.art,
        gruppe: input.gruppe.clone(),
        einsammeln: input.einsammeln.clone(),
        parent: input.parent.clone(),
        name,
        ring,
        rev: 1,
        uebernommen: None,
        map: None,
    };
    if input.base_rev == 0 {
        return create(world, cx, new);
    }
    let held = cx.visible(world, &input.id)?;
    let old = &held.value;
    cx.require(Action::DrawArea, &cx.gebiet_resource(old))?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    if new.art != old.art {
        return Err(Reason::WrongArt);
    }
    if new.parent != old.parent {
        return Err(Reason::BadParent);
    }
    let moved: Vec<Aufgabe> = Aufgabe::ALL.into_iter().filter(|a| new.zuteilung(*a) != old.zuteilung(*a)).collect();
    for aufgabe in &moved {
        // handing a Gebiet to another Gruppe takes the right to draw in both
        cx.require(Action::DrawArea, &cx.resource(old, *aufgabe))?;
        check_zuteilung(world, cx, &new, *aufgabe)?;
    }
    let collecting = old.blatt(Aufgabe::Einsammeln).filter(|_| moved.contains(&Aufgabe::Einsammeln));
    if collecting.is_some_and(|blatt| world.laeufe.values().any(|l| l.blatt == blatt && l.dabei().next().is_some())) {
        return Err(Reason::InUse);
    }
    if old.rev != input.base_rev {
        return Err(Reason::RevMismatch { current: old.rev });
    }
    if old.name == new.name && old.ring == new.ring && moved.is_empty() {
        return Ok(Judged::unchanged());
    }
    if old.ring != new.ring {
        let main = old.parent.as_ref().and_then(|p| world.gebiete.get(p)).map(|h| &h.value);
        geometry::outline(world, cx, &new.ring, old.art, main, &old.id)?;
        geometry::children_stay(world, &old.id, &new.ring)?;
    }
    // a new outline may need other cells and holds other houses: its map is made again
    let map = if old.ring == new.ring { old.map.clone() } else { None };
    let gebiet = Gebiet { rev: old.rev + 1, map, ..new };
    let moved = !moved.is_empty();
    Ok(Judged { rights_moved: moved, ..Judged::one(Event::GebietSet { gebiet, moved }) })
}

fn create(world: &World, cx: &Ctx, new: Gebiet) -> Result<Judged, Reason> {
    cx.require(Action::DrawArea, &cx.gebiet_resource(&new))?;
    for aufgabe in Aufgabe::ALL.into_iter().filter(|a| new.zuteilung(*a).is_some()) {
        check_zuteilung(world, cx, &new, aufgabe)?;
    }
    let main = main_area(world, cx, new.art, new.parent.as_ref())?;
    if world.gebiete.contains_key(&new.id) {
        return Err(Reason::Exists);
    }
    if world.gebiete.values().filter(|h| !h.deleted).count() as u32 >= cx.limits.max_gebiete {
        return Err(Reason::LimitReached { limit: cx.limits.max_gebiete });
    }
    geometry::outline(world, cx, &new.ring, new.art, main, &new.id)?;
    Ok(Judged::one(Event::GebietSet { gebiet: new, moved: false }))
}

pub(super) fn remove(world: &World, sheets: &impl Sheets, cx: &Ctx, id: &GebietId, base_rev: u64) -> J<Judged> {
    let held = cx.visible(world, id)?;
    let gebiet = &held.value;
    cx.require(Action::DrawArea, &cx.gebiet_resource(gebiet))?;
    if held.deleted {
        return Err(Reason::Deleted.into());
    }
    if gebiet.rev != base_rev {
        return Err(Reason::RevMismatch { current: gebiet.rev }.into());
    }
    if geometry::children(world, id).next().is_some() {
        return Err(Reason::HasChildren.into());
    }
    if world.laeufe.values().any(|l| l.status == LaufStatus::Active && &l.blatt.gebiet == id) {
        return Err(Reason::InUse.into());
    }
    let mut orphans = Counts::default();
    for (_, blatt) in gebiet.blaetter() {
        orphans = orphans + sheets.counts(&blatt).ok_or(No::Sheet(blatt))?;
    }
    Ok(Judged { orphans: Some(orphans), ..Judged::one(Event::GebietRemoved { id: id.clone(), rev: gebiet.rev + 1 }) })
}

/// The most houses a pinned map may say a Gebiet holds.
const MAX_HOUSES: u32 = 2_000_000;
/// The most metres of streets.
const MAX_STREETS_M: u32 = 200_000_000;

pub(super) fn pin(world: &World, cx: &Ctx, id: &GebietId, base_rev: u64, map: &MapPins) -> Result<Judged, Reason> {
    validate::id(id.as_str())?;
    let held = cx.visible(world, id)?;
    let gebiet = &held.value;
    cx.require(Action::DrawArea, &cx.gebiet_resource(gebiet))?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    if gebiet.rev != base_rev {
        return Err(Reason::RevMismatch { current: gebiet.rev });
    }
    if map.engine.is_empty()
        || map.engine.len() > 32
        || map.houses > MAX_HOUSES
        || map.streets_m.is_some_and(|m| m > MAX_STREETS_M)
        || !map.pins.iter().all(|p| is_name(&p.name))
    {
        return Err(Reason::BadValue);
    }
    // exactly the cells the outline needs, in their order: no piece missing, none from elsewhere
    let wanted = cells_of(&gebiet.ring).ok_or(Reason::TooLarge { limit: MAX_PINS as u32 })?;
    if map.pins.iter().map(|p| p.cell).ne(wanted.iter().copied()) {
        return Err(Reason::BadValue);
    }
    if gebiet.map.as_ref() == Some(map) {
        return Ok(Judged::unchanged());
    }
    let gebiet = Gebiet { map: Some(map.clone()), rev: gebiet.rev + 1, ..gebiet.clone() };
    Ok(Judged::one(Event::GebietSet { gebiet, moved: false }))
}
