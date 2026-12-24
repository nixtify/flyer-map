//! "Gebiet fertig" for a whole Gebiet in one task, and taking that back. It ends the Läufe there and touches no mark; taken back, they go on with those
//! who were out.
use super::{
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

/// The Gebiet and task, if the caller may say this of it: whoever may start a Lauf there, or was at it (`at_it`).
fn place(world: &World, cx: &Ctx, blatt: &BlattId, at_it: impl Fn(&Lauf) -> bool) -> Result<(Aufgabe, Resource), Reason> {
    let (held, resource) = cx.sheet(world, blatt)?;
    if !world.laeufe.values().any(|l| l.blatt == *blatt && at_it(l)) {
        cx.require(Action::StartRun, &resource)?;
    }
    if held.deleted {
        return Err(Reason::Deleted);
    }
    Ok((held.value.aufgabe(blatt).ok_or(Reason::NotFound)?, resource))
}

/// Was `who` at it in this Lauf when it ended with `fertig`?
fn until_then(lauf: &Lauf, fertig: &Fertig, who: &str) -> bool {
    fertig.laeufe.contains(&lauf.id) && lauf.mit.iter().any(|m| m.wer == who && m.bis.is_some() && m.bis == lauf.ended_at)
}

pub(super) fn set(world: &World, cx: &Ctx, input: &FertigIn) -> Result<Judged, Reason> {
    if input.fertig {
        say(world, cx, input)
    } else {
        take_back(world, cx, &input.blatt)
    }
}

fn say(world: &World, cx: &Ctx, input: &FertigIn) -> Result<Judged, Reason> {
    let blatt = &input.blatt;
    let said = world.fertig.get(blatt);
    // (two who were out together may both say it)
    let (aufgabe, _) = place(world, cx, blatt, |l| l.is_dabei(cx.principal) || said.is_some_and(|fertig| until_then(l, fertig, cx.principal)))?;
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
    let fertig = Fertig { at, laeufe: running.iter().map(|l| l.id.clone()).collect(), geschaetzt: input.geschaetzt };
    let mut judged = Judged::one(Event::FertigSet { blatt: blatt.clone(), fertig: Some(fertig) });
    judged.events.extend(running.into_iter().map(|l| ended(l, at.max(l.last_known()))));
    Ok(judged)
}

/// Those who were out until it was said may take it back, as whoever may start a Lauf there.
fn take_back(world: &World, cx: &Ctx, blatt: &BlattId) -> Result<Judged, Reason> {
    let Some(fertig) = world.fertig.get(blatt) else {
        place(world, cx, blatt, |_| false)?;
        return Ok(Judged::unchanged());
    };
    let (_, resource) = place(world, cx, blatt, |l| until_then(l, fertig, cx.principal))?;
    let mut judged = Judged::one(Event::FertigSet { blatt: blatt.clone(), fertig: None });
    // (one that cannot go on any more stays ended: the task came to rest, or it is too long ago)
    let again = fertig.laeufe.iter().filter_map(|id| world.laeufe.get(id));
    judged.events.extend(again.filter_map(|l| go_on(world, cx, l, &resource, None).ok()));
    Ok(judged)
}
