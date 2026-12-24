//! Removing marks and notes for good, and handing them from one Gebiet to another, in every task: a house that leaves a Gebiet leaves it for all. Both leave tombstones stamped by the server, each later than
//! the stamp it removes ([`Removal`]): an edit that was known then cannot bring the removed thing back, in whatever order it arrives.
use super::{sheet, Judged, Removal, J};
use crate::{
    answer::Reason,
    blatt::BlattId,
    clock::{ClockState, OpId},
    event::Event,
    ids::{LaufId, NoteId},
    key::Key,
    limits::MAX_KEYS,
    model::{Counts, Lauf, Notiz},
    note::is_note_key,
    rights::Ctx,
    schicht::{Geltung, Geltungen, Schicht},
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

type Marks<'s> = Vec<(&'s Key, &'s Mark)>;

/// What sits on `keys` in a sheet (on all, when `keys` is `None`).
struct Found<'s> {
    /// The live marks.
    marks: Marks<'s>,
    /// Those that only a Lauf that is taken back speaks of: nobody sees or counts them, but they would be there again with it.
    hidden: Marks<'s>,
    notes: Vec<&'s Notiz>,
}

impl<'s> Found<'s> {
    fn on(sheet: &'s Sheet, keys: Option<&BTreeSet<&Key>>) -> Found<'s> {
        let wanted = |key: &Key| keys.is_none_or(|set| set.contains(key));
        let marks = |which: fn(&Mark) -> bool| sheet.marks.iter().filter(|(key, m)| which(m) && wanted(key)).collect();
        Found { marks: marks(|m| !m.removed), hidden: marks(Mark::is_hidden), notes: sheet.notes.values().filter(|n| !n.deleted && wanted(&n.key)).collect() }
    }

    /// What there is to see of it.
    fn counts(&self) -> Counts {
        Counts { marks: self.marks.len() as u32, notes: self.notes.len() as u32 }
    }

    fn is_empty(&self) -> bool {
        self.marks.is_empty() && self.hidden.is_empty() && self.notes.is_empty()
    }

    fn stacks(&self) -> impl Iterator<Item = &(&'s Key, &'s Mark)> {
        self.marks.iter().chain(&self.hidden)
    }
}

/// What is removed, by the stamp that removes it (nearly always one stamp for all).
fn by_stamp(removal: &Removal, found: &Found) -> BTreeMap<OpId, (Vec<Key>, Vec<NoteId>)> {
    let mut groups: BTreeMap<OpId, (Vec<Key>, Vec<NoteId>)> = BTreeMap::new();
    for (key, mark) in found.stacks() {
        groups.entry(removal.of(mark.newest())).or_default().0.push((*key).clone());
    }
    for note in &found.notes {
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
        let found = Found::on(sheet(sheets, &blatt)?, wanted.as_ref());
        heaps.push((blatt, found));
    }
    let would = heaps.iter().fold(Counts::default(), |sum, (_, found)| sum + found.counts());
    if would != expect {
        return Err(Reason::ConfirmMismatch { marks: would.marks, notes: would.notes }.into());
    }
    if heaps.iter().all(|(_, found)| found.is_empty()) {
        return Ok(Judged::unchanged());
    }
    let removal = Removal::new(clock, cx.now);
    let mut events = Vec::new();
    for (blatt, found) in &heaps {
        for (rev, (keys, ids)) in by_stamp(&removal, found) {
            events.extend(keys.chunks(MAX_KEYS).map(|c| Event::MarksRemoved { blatt: blatt.clone(), keys: c.to_vec(), rev: rev.clone() }));
            events.extend(ids.chunks(MAX_KEYS).map(|c| Event::NotesRemoved { blatt: blatt.clone(), ids: c.to_vec(), rev: rev.clone() }));
        }
    }
    Ok(Judged { events, applied: would.marks + would.notes, ..Judged::default() })
}

/// Give the marks and notes on `keys` that are in `from` to `to`. A mark keeps its stamp, its author and what lies beneath it.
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
        let sheet_from = sheet(sheets, &from)?;
        let found = Found::on(sheet_from, Some(&keys));
        fits(sheet(sheets, &to)?, &found, cx)?;
        heaps.push(Heap { from, to, found, geltung: &sheet_from.geltung });
    }
    let marked: BTreeSet<&Key> = heaps.iter().flat_map(|h| h.found.marks.iter().map(|(key, _)| *key)).collect();
    let stale = keys.iter().filter(|key| !marked.contains(*key)).count() as u32;
    let applied = heaps.iter().fold(Counts::default(), |sum, h| sum + h.found.counts());
    let applied = applied.marks + applied.notes;
    if heaps.iter().all(|h| h.found.is_empty()) {
        return Ok(Judged { stale, ..Judged::default() });
    }
    let removal = Removal::new(clock, cx.now);
    let mut events = moved_laeufe(world, &heaps);
    events.extend(heaps.iter().flat_map(|h| h.events(&removal)));
    Ok(Judged { events, applied, stale, ..Judged::default() })
}

/// The Läufe whose houses go, each with the sheets it has some in then.
fn moved_laeufe(world: &World, heaps: &[Heap]) -> Vec<Event> {
    let mut laeufe: BTreeMap<LaufId, Lauf> = BTreeMap::new();
    for (heap, layer) in heaps.iter().flat_map(|h| h.found.stacks().flat_map(move |(_, m)| m.said().into_iter().map(move |s| (h, s)))) {
        let Some(lauf) = layer.lauf.and_then(|id| world.laeufe.get(&id)) else { continue };
        if lauf.blatt != heap.to && !lauf.auch.contains(&heap.to) {
            laeufe.entry(lauf.id.clone()).or_insert_with(|| Lauf { rev: lauf.rev + 1, ..lauf.clone() }).auch.insert(heap.to.clone());
        }
    }
    laeufe.into_values().map(|lauf| Event::LaufSet { lauf, moved: false }).collect()
}

fn fits(sheet: &Sheet, found: &Found, cx: &Ctx) -> Result<(), Reason> {
    if sheet.outgrows(cx.limits.max_marks_per_gebiet, found.stacks().map(|(_, m)| m.layers()).sum()) {
        return Err(Reason::LimitReached { limit: cx.limits.max_marks_per_gebiet });
    }
    if sheet.notes.len() + found.notes.len() > cx.limits.max_notes_per_gebiet as usize {
        return Err(Reason::LimitReached { limit: cx.limits.max_notes_per_gebiet });
    }
    Ok(())
}

/// What goes from one sheet to the sheet of the same task in another Gebiet.
struct Heap<'s> {
    from: BlattId,
    to: BlattId,
    found: Found<'s>,
    geltung: &'s Geltungen,
}

impl Heap<'_> {
    /// Everything arrives in the new sheet, then the old one is told what left it.
    fn events(&self, removal: &Removal) -> Vec<Event> {
        let arrive =
            |key: &Key, s: Schicht| Event::MarkSet { blatt: self.to.clone(), key: key.clone(), status: s.status, op: s.op, by: Some(s.by), lauf: s.lauf };
        let mut events: Vec<Event> = self.found.stacks().flat_map(|(key, m)| m.said().into_iter().map(|s| arrive(key, s))).collect();
        // whether the Läufe they were made in count, as it is known where they come from
        let laeufe: BTreeSet<LaufId> = events.iter().filter_map(|e| if let Event::MarkSet { lauf, .. } = e { lauf.clone() } else { None }).collect();
        for (lauf, word) in self.geltung.iter().filter(|(lauf, _)| laeufe.contains(lauf)) {
            if let Geltung::Stand { rev, gilt } = word {
                events.push(Event::LaufGilt { blatt: self.to.clone(), lauf: lauf.clone(), gilt: *gilt, rev: *rev });
            }
        }
        events.extend(self.found.notes.iter().map(|n| Event::NoteSet { note: Notiz { blatt: self.to.clone(), ..(*n).clone() } }));
        for (rev, (keys, ids)) in by_stamp(removal, &self.found) {
            for part in 0..keys.len().max(ids.len()).div_ceil(MAX_KEYS) {
                let keys = keys.iter().skip(part * MAX_KEYS).take(MAX_KEYS).cloned().collect();
                let notes = ids.iter().skip(part * MAX_KEYS).take(MAX_KEYS).cloned().collect();
                events.push(Event::HandedOver { from: self.from.clone(), to: self.to.clone(), keys, notes, rev: rev.clone() });
            }
        }
        events
    }
}
