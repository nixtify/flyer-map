//! Removing marks and notes for good, and handing them from one Gebiet to another, in every task: a house that leaves a Gebiet leaves it for all. Both leave tombstones stamped by the server, each later than
//! the stamp it removes ([`Removal`]): an edit that was known then cannot bring the removed thing back, in whatever order it arrives.
use super::{sheet, Judged, Recount, Removal, J};
use crate::{
    answer::Reason,
    blatt::BlattId,
    clock::{ClockState, OpId},
    event::Event,
    ids::NoteId,
    key::Key,
    limits::MAX_KEYS,
    model::{Counts, Notiz},
    note::is_note_key,
    rights::Ctx,
    sheet::{Mark, Sheet},
    state::Sheets,
    world::World,
};
use fm_rights::{Action, GebietId};
use std::collections::{BTreeMap, BTreeSet};

fn distinct(keys: &[Key], accepts: impl Fn(&Key) -> bool) -> Result<BTreeSet<&Key>, Reason> {
    if keys.is_empty() {
        return Err(Reason::BadValue);
    }
    if keys.len() > MAX_KEYS {
        return Err(Reason::TooLarge { limit: MAX_KEYS as u32 });
    }
    if !keys.iter().all(accepts) {
        return Err(Reason::BadKey);
    }
    Ok(keys.iter().collect())
}

/// The live marks and notes of a sheet that sit on `keys` (all of them when `keys` is `None`).
fn found<'s>(sheet: &'s Sheet, keys: Option<&BTreeSet<&Key>>) -> (Vec<(&'s Key, &'s Mark)>, Vec<&'s Notiz>) {
    let wanted = |key: &Key| keys.is_none_or(|set| set.contains(key));
    (sheet.live_marks().filter(|(key, _)| wanted(key)).collect(), sheet.notes.values().filter(|n| !n.deleted && wanted(&n.key)).collect())
}

/// What is removed, by the stamp that removes it (nearly always one stamp for all).
fn by_stamp(removal: &Removal, marks: &[(&Key, &Mark)], notes: &[&Notiz]) -> BTreeMap<OpId, (Vec<Key>, Vec<NoteId>)> {
    let mut groups: BTreeMap<OpId, (Vec<Key>, Vec<NoteId>)> = BTreeMap::new();
    for (key, mark) in marks {
        groups.entry(removal.of(&mark.op)).or_default().0.push((*key).clone());
    }
    for note in notes {
        groups.entry(removal.of(&note.rev)).or_default().1.push(note.id.clone());
    }
    groups
}

/// Remove marks and notes of a Gebiet. Without `keys`: every orphan of a deleted Gebiet; with `keys`: those on these keys, of a live or deleted
/// Gebiet. `expect` must be what would be removed now: the person has seen the numbers and agreed to them.
pub(super) fn clean(
    world: &World,
    sheets: &impl Sheets,
    cx: &Ctx,
    clock: &mut ClockState,
    gebiet: &GebietId,
    keys: Option<&[Key]>,
    expect: Counts,
) -> J<Judged> {
    let held = cx.visible(world, gebiet)?;
    cx.require(Action::DrawArea, &cx.gebiet_resource(&held.value))?;
    let wanted = match keys {
        None if !held.deleted => return Err(Reason::NotDeleted.into()),
        None => None,
        Some(list) => Some(distinct(list, |k| k.is_wire_valid() || is_note_key(k.as_str()))?),
    };
    let mut heaps = Vec::new();
    for (_, blatt) in held.value.blaetter() {
        let (marks, notes) = found(sheet(sheets, &blatt)?, wanted.as_ref());
        heaps.push((blatt, marks, notes));
    }
    let would = heaps.iter().fold(Counts::default(), |sum, (_, marks, notes)| sum + Counts { marks: marks.len() as u32, notes: notes.len() as u32 });
    if would != expect {
        return Err(Reason::ConfirmMismatch { marks: would.marks, notes: would.notes }.into());
    }
    if would == Counts::default() {
        return Ok(Judged::unchanged());
    }
    let removal = Removal::new(clock, cx.now);
    let mut events = Vec::new();
    for (blatt, marks, notes) in &heaps {
        for (rev, (keys, ids)) in by_stamp(&removal, marks, notes) {
            events.extend(keys.chunks(MAX_KEYS).map(|c| Event::MarksRemoved { blatt: blatt.clone(), keys: c.to_vec(), rev: rev.clone() }));
            events.extend(ids.chunks(MAX_KEYS).map(|c| Event::NotesRemoved { blatt: blatt.clone(), ids: c.to_vec(), rev: rev.clone() }));
        }
    }
    let recount = heaps.iter().map(|(blatt, ..)| Recount::all(blatt)).collect();
    Ok(Judged { events, applied: would.marks + would.notes, recount, ..Judged::default() })
}

/// Give the marks and notes on `keys` that are in `from` to `to`. A mark keeps its stamp and its author.
pub(super) fn hand_over(world: &World, sheets: &impl Sheets, cx: &Ctx, clock: &mut ClockState, from: &GebietId, to: &GebietId, keys: &[Key]) -> J<Judged> {
    if from == to {
        return Err(Reason::BadValue.into());
    }
    let keys = distinct(keys, Key::is_wire_valid)?;
    let (source, target) = (cx.visible(world, from)?, cx.visible(world, to)?);
    cx.require(Action::DrawArea, &cx.gebiet_resource(&source.value))?;
    cx.require(Action::DrawArea, &cx.gebiet_resource(&target.value))?;
    if target.deleted {
        return Err(Reason::Deleted.into());
    }
    if source.value.art != target.value.art {
        return Err(Reason::WrongArt.into());
    }
    let mut heaps = Vec::new();
    for ((_, from), (_, to)) in source.value.blaetter().into_iter().zip(target.value.blaetter()) {
        let (marks, notes) = found(sheet(sheets, &from)?, Some(&keys));
        fits(sheet(sheets, &to)?, marks.len(), notes.len(), cx)?;
        heaps.push(Heap { from, to, marks, notes });
    }
    let marked: BTreeSet<&Key> = heaps.iter().flat_map(|h| h.marks.iter().map(|(key, _)| *key)).collect();
    let stale = keys.iter().filter(|key| !marked.contains(*key)).count() as u32;
    let applied = heaps.iter().map(|h| h.marks.len() + h.notes.len()).sum::<usize>() as u32;
    if applied == 0 {
        return Ok(Judged { stale, ..Judged::default() });
    }
    let removal = Removal::new(clock, cx.now);
    let events = heaps.iter().flat_map(|h| h.events(&removal)).collect();
    let recount = heaps.iter().flat_map(|h| [Recount::all(&h.from), Recount::all(&h.to)]).collect();
    Ok(Judged { events, applied, stale, recount, ..Judged::default() })
}

fn fits(sheet: &Sheet, marks: usize, notes: usize, cx: &Ctx) -> Result<(), Reason> {
    for (held, more, limit) in [(sheet.marks.len(), marks, cx.limits.max_marks_per_gebiet), (sheet.notes.len(), notes, cx.limits.max_notes_per_gebiet)] {
        if (held as u32).saturating_add(more as u32) > limit {
            return Err(Reason::LimitReached { limit });
        }
    }
    Ok(())
}

/// What goes from one sheet to the sheet of the same task in another Gebiet.
struct Heap<'s> {
    from: BlattId,
    to: BlattId,
    marks: Vec<(&'s Key, &'s Mark)>,
    notes: Vec<&'s Notiz>,
}

impl Heap<'_> {
    /// Everything arrives in the new sheet, then the old one is told what left it.
    fn events(&self, removal: &Removal) -> Vec<Event> {
        let arrive = |(key, m): &(&Key, &Mark)| Event::MarkSet {
            blatt: self.to.clone(),
            key: (*key).clone(),
            status: m.status,
            op: m.op.clone(),
            by: Some(m.by.clone()),
        };
        let mut events: Vec<Event> = self.marks.iter().map(arrive).collect();
        events.extend(self.notes.iter().map(|n| Event::NoteSet { note: Notiz { blatt: self.to.clone(), ..(*n).clone() } }));
        for (rev, (keys, ids)) in by_stamp(removal, &self.marks, &self.notes) {
            for part in 0..keys.len().max(ids.len()).div_ceil(MAX_KEYS) {
                let keys = keys.iter().skip(part * MAX_KEYS).take(MAX_KEYS).cloned().collect();
                let notes = ids.iter().skip(part * MAX_KEYS).take(MAX_KEYS).cloned().collect();
                events.push(Event::HandedOver { from: self.from.clone(), to: self.to.clone(), keys, notes, rev: rev.clone() });
            }
        }
        events
    }
}
