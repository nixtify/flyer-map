//! The edits of this device that the server has not confirmed, as an overlay: for every mark and note they touch, the newest pending edit. And what
//! the pending commands are judged on ahead of the server ([`Looking`]).
use crate::stored::StoredOutbox;
use fm_domain::{BlattId, Body, Command, Counts, Key, MarkIn, NoteId, NoteIn, Sheet, Sheets};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub(crate) struct Overlay {
    pub marks: BTreeMap<BlattId, BTreeMap<Key, MarkIn>>,
    pub notes: BTreeMap<NoteId, NoteIn>,
}

impl Overlay {
    pub fn mark(&mut self, blatt: &BlattId, mark: &MarkIn) {
        let held = self.marks.entry(blatt.clone()).or_default();
        if held.get(&mark.key).is_none_or(|old| old.op < mark.op) {
            held.insert(mark.key.clone(), mark.clone());
        }
    }
    fn note(&mut self, note: &NoteIn) {
        if self.notes.get(&note.id).is_none_or(|old| old.rev < note.rev) {
            self.notes.insert(note.id.clone(), note.clone());
        }
    }
    fn command(&mut self, command: &Command) {
        match &command.body {
            Body::Marks { blatt, marks } => marks.iter().for_each(|m| self.mark(blatt, m)),
            Body::Note { note } => self.note(note),
            _ => {}
        }
    }

    /// Everything pending in an outbox, at whatever stage: answered and settling, sent, queued, gathered.
    pub fn of(out: &StoredOutbox) -> Overlay {
        let mut overlay = Overlay::default();
        out.settling.iter().for_each(|(_, c)| overlay.command(c));
        out.inflight.iter().chain(&out.queue).for_each(|c| overlay.command(c));
        for (blatt, marks) in &out.marks {
            marks.values().for_each(|m| overlay.mark(blatt, m));
        }
        out.notes.values().for_each(|n| overlay.note(n));
        overlay
    }
}

/// Is the command about the world (and not a batch of marks or a note)?
pub(crate) fn of_world(body: &Body) -> bool {
    !matches!(body, Body::Marks { .. } | Body::Note { .. })
}

/// Sheets that can be read and not written: for judging a command ahead of the server without touching the confirmed copy.
pub(crate) struct Looking<'a>(pub &'a BTreeMap<BlattId, Sheet>);

impl Sheets for Looking<'_> {
    fn get(&self, blatt: &BlattId) -> Option<&Sheet> {
        self.0.get(blatt)
    }
    fn get_mut(&mut self, _: &BlattId) -> Option<&mut Sheet> {
        None
    }
    /// A sheet that is not held counts as empty: how much a deleted Gebiet or Lauf leaves behind is for the server to say, and
    /// the deletion shows at once.
    fn counts(&self, blatt: &BlattId) -> Option<Counts> {
        Some(self.0.get(blatt).map(Sheet::counts).unwrap_or_default())
    }
}
