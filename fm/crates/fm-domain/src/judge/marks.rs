//! Marks: edits of the status of houses and streets. The right to mark is asked once for the sheet; each edit is judged on its own (key, stamp).
//! The newest stamp per key wins, whatever the order or the number of deliveries: an edit that is not newer is `stale`, and says so. One that lost to a mark
//! of another Lauf is kept beneath it all the same ([`crate::Schicht`]): it counts if that Lauf is taken back.
use super::{lauf, sheet, validate, Judged, J};
use crate::{
    answer::{Reason, Refused},
    blatt::BlattId,
    command::MarkIn,
    event::Event,
    ids::LaufId,
    key::Key,
    limits::MAX_MARKS,
    rights::Ctx,
    schicht::Geltung,
    sheet::{Mark, Sheet},
    state::Sheets,
    world::World,
};
use fm_rights::Action;
use std::collections::BTreeMap;

/// Made in a Lauf that was thrown away before the phone was heard of again? (What it marked after the end of that Lauf was made in none.)
fn thrown_away(mark: &MarkIn, stored: &Sheet) -> bool {
    match mark.lauf.as_ref().and_then(|lauf| stored.geltung.get(lauf)) {
        Some(Geltung::Weg { bis }) => mark.nachtrag || mark.op.decode().is_some_and(|c| c.wall <= *bis),
        _ => false,
    }
}

pub(super) fn run(world: &World, sheets: &impl Sheets, cx: &Ctx, blatt: &BlattId, marks: &[MarkIn]) -> J<Judged> {
    if marks.is_empty() {
        return Err(Reason::BadValue.into());
    }
    if marks.len() > MAX_MARKS {
        return Err(Reason::TooLarge { limit: MAX_MARKS as u32 }.into());
    }
    let (held, resource) = cx.sheet(world, blatt)?;
    if held.deleted {
        return Err(Reason::Deleted.into());
    }
    cx.require(Action::Mark, &resource)?;
    let aufgabe = held.value.aufgabe(blatt).ok_or(Reason::NotFound)?;
    let stored = sheet(sheets, blatt)?;
    // judge each edit on its own; of several for one key in the batch only the newest is looked at
    let mut done = Judged::default();
    let mut newest: BTreeMap<&Key, (usize, &MarkIn)> = BTreeMap::new();
    for (index, mark) in marks.iter().enumerate() {
        let refuse = |reason| Refused { index: index as u32, reason };
        if !mark.key.is_wire_valid() {
            done.refused.push(refuse(Reason::BadKey));
        } else if let Err(reason) = validate::stamp(&mark.op, cx.now, cx.limits) {
            done.refused.push(refuse(reason));
        } else if !cx.in_time(&mark.op) {
            done.refused.push(refuse(Reason::RunEnded));
        } else if !mark.op.decode().is_some_and(|c| world.rahmen.takes(aufgabe, c.wall)) {
            done.refused.push(refuse(Reason::AufgabeRuht));
        } else if thrown_away(mark, stored) {
            done.refused.push(refuse(Reason::Deleted));
        } else if newest.get(&mark.key).is_some_and(|(_, prior)| prior.op >= mark.op) {
            done.stale += 1;
        } else {
            done.stale += u32::from(newest.insert(&mark.key, (index, mark)).is_some());
        }
    }
    // against what is held (a tombstone is held too: an edit older than the removal stays removed)
    let mut winners: Vec<(&MarkIn, Option<LaufId>)> = Vec::new();
    let mut new_rows = 0u32;
    for (_, mark) in newest.values() {
        let lauf = lauf::of_mark(world, cx, blatt, &resource, mark);
        let new = Mark { status: mark.status, op: mark.op.clone(), by: cx.principal.to_string(), lauf: lauf.clone(), removed: false, darunter: Vec::new() };
        if stored.with_mark(&mark.key, new).is_none() {
            done.stale += 1;
            continue;
        }
        new_rows += u32::from(!stored.marks.contains_key(&mark.key));
        winners.push((mark, lauf));
    }
    if new_rows > 0 && (stored.marks.len() as u32).saturating_add(new_rows) > cx.limits.max_marks_per_gebiet {
        return Err(Reason::LimitReached { limit: cx.limits.max_marks_per_gebiet }.into());
    }
    // oldest stamp first: the order in the log is the order of the race
    winners.sort_by(|(a, _), (b, _)| a.op.cmp(&b.op));
    done.applied = winners.len() as u32;
    let set =
        |(m, lauf): (&MarkIn, Option<LaufId>)| Event::MarkSet { blatt: blatt.clone(), key: m.key.clone(), status: m.status, op: m.op.clone(), by: None, lauf };
    done.events = winners.into_iter().map(set).collect();
    done.refused.sort_by_key(|r| r.index);
    Ok(done)
}
