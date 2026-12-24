//! Gruppen: the teams of an Aktion. Creating and deleting one is a matter of the Aktion, changing one a matter of that Gruppe.
use super::{validate, Judged};
use crate::{
    answer::Reason,
    command::GruppeIn,
    event::Event,
    limits::{COLORS, MAX_PERSONS},
    model::Gruppe,
    rights::Ctx,
    world::World,
};
use fm_rights::{Action, Aufgabe, GruppeId};

pub(super) fn upsert(world: &World, cx: &Ctx, input: &GruppeIn) -> Result<Judged, Reason> {
    validate::id(input.id.as_str())?;
    let name = validate::name(&input.name)?;
    if input.color >= COLORS {
        return Err(Reason::BadValue);
    }
    if input.size.is_some_and(|n| n > MAX_PERSONS) {
        return Err(Reason::BadValue);
    }
    let set = |rev| Judged::one(Event::GruppeSet { gruppe: Gruppe { id: input.id.clone(), name: name.clone(), color: input.color, size: input.size, rev } });
    let stored = world.gruppen.get(&input.id);
    if input.base_rev == 0 {
        cx.require(Action::ManageGroup, &cx.aktion_resource())?;
        if stored.is_some() {
            return Err(Reason::Exists);
        }
        let live = world.gruppen.values().filter(|h| !h.deleted).count() as u32;
        if live >= cx.limits.max_gruppen {
            return Err(Reason::LimitReached { limit: cx.limits.max_gruppen });
        }
        return Ok(set(1));
    }
    cx.require(Action::ManageGroup, &cx.gruppe_resource(&input.id))?;
    let held = stored.ok_or(Reason::NotFound)?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    let old = &held.value;
    if old.rev != input.base_rev {
        return Err(Reason::RevMismatch { current: old.rev });
    }
    if old.name == name && old.color == input.color && old.size == input.size {
        return Ok(Judged::unchanged());
    }
    Ok(set(old.rev + 1))
}

pub(super) fn remove(world: &World, cx: &Ctx, id: &GruppeId, base_rev: u64) -> Result<Judged, Reason> {
    validate::id(id.as_str())?;
    cx.require(Action::ManageGroup, &cx.aktion_resource())?;
    let held = world.gruppen.get(id).ok_or(Reason::NotFound)?;
    if held.deleted {
        return Err(Reason::Deleted);
    }
    if held.value.rev != base_rev {
        return Err(Reason::RevMismatch { current: held.value.rev });
    }
    if world.gebiete.values().any(|h| !h.deleted && Aufgabe::ALL.iter().any(|a| h.value.zuteilung(*a) == Some(id))) {
        return Err(Reason::HasChildren);
    }
    Ok(Judged::one(Event::GruppeRemoved { id: id.clone(), rev: held.value.rev + 1 }))
}
