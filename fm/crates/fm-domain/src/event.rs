//! The log. Every change of the state of an Aktion is one numbered [`Entry`]; the state is a function of the entries alone ([`crate::apply`]).
//!
//! Every event is about one Gebiet, or one sheet of it (or about Gruppen or the whole Aktion), so that "who is told" is one question about one thing. A hand-over between two Gebiete is
//! therefore two kinds of event: the marks and notes arrive in the new Gebiet as `MarkSet` and `NoteSet`, and the old Gebiet is told what left it
//! (`HandedOver`).
use crate::{
    blatt::BlattId,
    clock::OpId,
    fertig::Fertig,
    ids::{LaufId, NoteId},
    key::Key,
    model::{Gebiet, Gruppe, Lauf, Notiz},
    rahmen::Rahmen,
    status::Status,
};
use fm_rights::{GebietId, GruppeId};
use serde::{Deserialize, Serialize};

/// One thing that happened. State-carrying variants hold the whole new state of the thing they name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum Event {
    /// The winner of a race on `key` in `blatt`. Who made it is the `by` of the entry, unless `by` here names someone else: a mark that is handed
    /// over to another Gebiet keeps its author.
    MarkSet {
        #[serde(rename = "gebiet")]
        blatt: BlattId,
        key: Key,
        status: Status,
        op: OpId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
        /// The Lauf it was made in.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lauf: Option<LaufId>,
    },
    /// Marks cleaned away. They stay as tombstones stamped `rev` by the server: an older edit that arrives later does not bring them back.
    MarksRemoved {
        #[serde(rename = "gebiet")]
        blatt: BlattId,
        keys: Vec<Key>,
        rev: OpId,
    },
    NoteSet {
        note: Notiz,
    },
    NotesRemoved {
        #[serde(rename = "gebiet")]
        blatt: BlattId,
        ids: Vec<NoteId>,
        rev: OpId,
    },
    /// Marks on `keys` and the notes `notes` left `from` for `to`. They arrive in `to` as `MarkSet` and `NoteSet`, which only those who read `to`
    /// are shown; this event is for `from`, where they become tombstones stamped `rev`.
    HandedOver {
        from: BlattId,
        to: BlattId,
        keys: Vec<Key>,
        notes: Vec<NoteId>,
        rev: OpId,
    },
    /// The time window or the tasks of the Aktion changed.
    RahmenSet {
        rahmen: Rahmen,
    },
    GruppeSet {
        gruppe: Gruppe,
    },
    GruppeRemoved {
        id: GruppeId,
        rev: u64,
    },
    GebietSet {
        gebiet: Gebiet,
        /// It was given to another Gruppe with this (for either task): somebody who knew of it may no longer. Whoever may not be told of this
        /// event cannot know whether they are one of them, and starts over.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        moved: bool,
    },
    GebietRemoved {
        id: GebietId,
        rev: u64,
    },
    /// Somebody said that a Gebiet is done in one task, or (`None`) took that back.
    FertigSet {
        #[serde(rename = "gebiet")]
        blatt: BlattId,
        fertig: Option<Fertig>,
    },
    /// A Lauf was opened, changed or recounted.
    LaufSet {
        lauf: Lauf,
        /// With this it began, or stopped, to let its guests in ([`crate::rights::lets_guests_in`]): they start over, for what they may see came or went.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        moved: bool,
    },
    /// A Lauf ended (the whole final state).
    LaufEnded {
        lauf: Lauf,
    },
    /// A Lauf is gone, as it was at the end. Its id is never used again.
    LaufRemoved {
        lauf: Lauf,
    },
    /// What was marked in this Lauf does not count any more, or counts again. One event however many houses that is; `rev` is that of the Lauf.
    LaufGilt {
        #[serde(rename = "gebiet")]
        blatt: BlattId,
        lauf: LaufId,
        gilt: bool,
        rev: u64,
    },
    /// What was marked in this Lauf until `bis`, its end, is dropped for good, and what lay beneath counts again.
    LaufVerworfen {
        #[serde(rename = "gebiet")]
        blatt: BlattId,
        lauf: LaufId,
        bis: u64,
    },
    /// What an older version wrote when somebody took a Gebiet over, or gave it back. Read when a server starts, for what is not saved yet.
    Collected {
        gebiet: GebietId,
        by: String,
        at: u64,
    },
    Released {
        gebiet: GebietId,
    },
}

/// A numbered event. `seq` has no gaps: it is the position in the log and the cursor of every device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub seq: u64,
    /// Server time, ms.
    pub at: u64,
    /// The principal that caused it (an opaque label, never a name).
    pub by: String,
    pub event: Event,
}

impl Event {
    /// A short stable name, for counters (no data in it).
    pub fn kind(&self) -> &'static str {
        match self {
            Event::MarkSet { .. } => "mark-set",
            Event::MarksRemoved { .. } => "marks-removed",
            Event::NoteSet { .. } => "note-set",
            Event::NotesRemoved { .. } => "notes-removed",
            Event::HandedOver { .. } => "handed-over",
            Event::RahmenSet { .. } => "rahmen-set",
            Event::GruppeSet { .. } => "gruppe-set",
            Event::GruppeRemoved { .. } => "gruppe-removed",
            Event::GebietSet { .. } => "gebiet-set",
            Event::GebietRemoved { .. } => "gebiet-removed",
            Event::FertigSet { .. } => "fertig-set",
            Event::Collected { .. } => "collected",
            Event::Released { .. } => "released",
            Event::LaufSet { .. } => "lauf-set",
            Event::LaufEnded { .. } => "lauf-ended",
            Event::LaufRemoved { .. } => "lauf-removed",
            Event::LaufGilt { .. } => "lauf-gilt",
            Event::LaufVerworfen { .. } => "lauf-verworfen",
        }
    }

    /// The Gebiet the event is about, when it is about one (rights are decided on it); `None` for Gruppen and the Aktion as such.
    pub fn gebiet(&self) -> Option<&GebietId> {
        match self {
            Event::FertigSet { blatt, .. } => Some(&blatt.gebiet),
            Event::GebietSet { gebiet, .. } => Some(&gebiet.id),
            Event::GebietRemoved { id, .. } => Some(id),
            Event::LaufSet { lauf, .. } | Event::LaufEnded { lauf } | Event::LaufRemoved { lauf } => Some(&lauf.blatt.gebiet),
            Event::Collected { gebiet, .. } | Event::Released { gebiet } => Some(gebiet),
            Event::RahmenSet { .. } | Event::GruppeSet { .. } | Event::GruppeRemoved { .. } => None,
            _ => self.sheet().map(|blatt| &blatt.gebiet),
        }
    }

    /// The sheet whose marks or notes the event changes; `None` for what happens in the world.
    pub fn sheet(&self) -> Option<&BlattId> {
        match self {
            Event::MarkSet { blatt, .. } | Event::MarksRemoved { blatt, .. } | Event::NotesRemoved { blatt, .. } | Event::HandedOver { from: blatt, .. } => {
                Some(blatt)
            }
            Event::LaufGilt { blatt, .. } | Event::LaufVerworfen { blatt, .. } => Some(blatt),
            Event::NoteSet { note } => Some(&note.blatt),
            _ => None,
        }
    }
}
