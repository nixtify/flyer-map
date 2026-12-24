//! "Gebiet fertig" for a whole Gebiet in one task, and taking that back. It ends the Läufe there and touches no mark; taken back, they go on with those
//! who were out.
use super::{
    collect::free,
    geometry::children,
    lauf::{ended, go_on, moment, RESUME_WITHIN_MS},
    Judged,
};
use crate::{
    answer::Reason,
    blatt::BlattId,
    command::FertigIn,
    event::Event,
    fertig::Fertig,
    model::{Lauf, LaufStatus},
    rights::Ctx,
    world::World,
};
use fm_rights::{Action, Aufgabe, Resource};

/// The Gebiet and task, if the caller may say this of it: whoever may start a Lauf there; or who is at it and may mark there; or who was, until this
/// was said (`fertig`), and may still take it over.
fn place(world: &World, cx: &Ctx, blatt: &BlattId, fertig: Option<&Fertig>) -> Result<(Aufgabe, Resource), Reason> {
    let (held, resource) = cx.sheet(world, blatt)?;
    let mine = |lauf: &&Lauf| lauf.blatt == *blatt && lauf.is_dabei(cx.principal);
    let until_then = |fertig: &Fertig| fertig.laeufe.iter().filter_map(|id| world.laeufe.get(id)).any(|l| l.stayed(cx.principal));
    if world.laeufe.values().any(|l| mine(&l)) {
        cx.require(Action::Mark, &resource)?;
    } else if fertig.is_some_and(until_then) {
        cx.require(Action::Collect, &resource)?;
        free(cx, &resource)?;
    } else {
        cx.require(Action::StartRun, &resource)?;
    }
    if held.deleted {
        return Err(Reason::Deleted);
    }
    Ok((held.value.aufgabe(blatt).ok_or(Reason::NotFound)?, resource))
}

pub(super) fn set(world: &World, cx: &Ctx, input: &FertigIn) -> Result<Judged, Reason> {
    if input.fertig {
        say(world, cx, input)
    } else {
        take_back(world, cx, input)
    }
}

fn say(world: &World, cx: &Ctx, input: &FertigIn) -> Result<Judged, Reason> {
    let blatt = &input.blatt;
    let said = world.fertig.get(blatt);
    // (two who were out together may both say it)
    let (aufgabe, _) = place(world, cx, blatt, said)?;
    if children(world, &blatt.gebiet).next().is_some() {
        return Err(Reason::NotLeaf);
    }
    if said.is_some() {
        return Ok(Judged::unchanged());
    }
    if input.geschaetzt > RESUME_WITHIN_MS {
        return Err(Reason::BadValue);
    }
    let at = moment(input.at, cx.now.saturating_sub(RESUME_WITHIN_MS), cx);
    if !world.rahmen.takes(aufgabe, at) {
        return Err(Reason::AufgabeRuht);
    }
    let running: Vec<&Lauf> = world.laeufe.values().filter(|l| l.status == LaufStatus::Active && l.blatt == *blatt).collect();
    // a phone without a network said it, and meanwhile somebody took it back or went on: then it was not done
    let went_on = |l: &&Lauf| l.changes().windows(2).any(|w| w[0].paused && !w[1].paused && w[1].at > at);
    if running.iter().any(went_on) {
        return Ok(Judged::unchanged());
    }
    let fertig = Fertig { at, laeufe: running.iter().map(|l| l.id.clone()).collect(), geschaetzt: input.geschaetzt };
    let mut judged = Judged::one(Event::FertigSet { blatt: blatt.clone(), fertig: Some(fertig) });
    judged.events.extend(running.into_iter().map(|l| ended(l, at.max(l.last_known()))));
    Ok(judged)
}

/// Those who were out until it was said may take it back, as whoever may start a Lauf there.
fn take_back(world: &World, cx: &Ctx, input: &FertigIn) -> Result<Judged, Reason> {
    let blatt = &input.blatt;
    let fertig = world.fertig.get(blatt);
    let (_, resource) = place(world, cx, blatt, fertig)?;
    let Some(fertig) = fertig else { return Ok(Judged::unchanged()) };
    let mut judged = Judged::one(Event::FertigSet { blatt: blatt.clone(), fertig: None });
    // (one that cannot go on any more stays ended: the task came to rest, or it is too long ago)
    let again = fertig.laeufe.iter().filter_map(|id| world.laeufe.get(id));
    judged.events.extend(again.filter_map(|l| go_on(world, cx, l, &resource, input.at).ok()));
    Ok(judged)
}
