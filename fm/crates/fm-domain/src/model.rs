//! The things an Aktion holds. Revisions (`rev`) count up by one with every change of the thing; marks and notes are last-writer-wins registers
//! stamped with the clock of the device that made them instead.
use crate::{
    blatt::BlattId,
    clock::OpId,
    ids::{LaufId, NoteId},
    key::Key,
    note::{Flag, Pin},
    status::Status,
};
use fm_rights::{Aufgabe, Capability, GebietId, GruppeId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A closed ring of `[longitude, latitude]` points, like GeoJSON: the first point is repeated at the end.
pub type Ring = Vec<[f64; 2]>;

/// A team of the Aktion. Its colour is an index into the palette of the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gruppe {
    pub id: GruppeId,
    pub name: String,
    pub color: u8,
    /// How many people it has, as its lead says: not everybody has a device or an account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u16>,
    /// What its Members may do or not, where that differs from the standard of the role (of [`Capability::OF_A_TEAM`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub schalter: BTreeMap<Capability, bool>,
    pub rev: u64,
}

/// What a Gebiet was drawn for. It never changes after creation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Art {
    /// For both tasks: distributed in and, later, collected in.
    Austeilen,
    /// For collecting only: a main area, or a sub-area inside one.
    Abholen,
}

/// Who took a Gebiet over (to collect in it), and when (server time, ms).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collected {
    pub by: String,
    pub at: u64,
}

/// A piece of the map to work. For each task it is given to a Gruppe of its own, or to none yet: then only the Admin works in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gebiet {
    pub id: GebietId,
    pub art: Art,
    /// The Gruppe that distributes in it (Austeilen only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gruppe: Option<GruppeId>,
    /// The Gruppe that collects in it. Not while a Helper has taken it over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub einsammeln: Option<GruppeId>,
    /// Abholen only: the main area this sub-area lies in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<GebietId>,
    pub name: String,
    pub ring: Ring,
    pub rev: u64,
    /// Set while somebody has taken the Gebiet over to collect in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collected: Option<Collected>,
    /// The pieces of map its houses come from. Gone when the outline changes: the new one may need other cells and holds other houses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<crate::map::MapPins>,
}

impl Gebiet {
    /// The task it was drawn for: whoever may draw there decides over its outline and its name.
    pub fn own(&self) -> Aufgabe {
        match self.art {
            Art::Austeilen => Aufgabe::Verteilen,
            Art::Abholen => Aufgabe::Einsammeln,
        }
    }

    /// Its sheets, one per task it is worked in.
    pub fn blaetter(&self) -> Vec<(Aufgabe, BlattId)> {
        let own = (self.own(), BlattId::own(&self.id));
        match self.art {
            Art::Austeilen => vec![own, (Aufgabe::Einsammeln, BlattId::second(&self.id))],
            Art::Abholen => vec![own],
        }
    }

    /// The sheet of a task; `None` when it is not worked in that task.
    pub fn blatt(&self, aufgabe: Aufgabe) -> Option<BlattId> {
        self.blaetter().into_iter().find(|(a, _)| *a == aufgabe).map(|(_, blatt)| blatt)
    }

    /// The task of one of its sheets; `None` when it has no such sheet.
    pub fn aufgabe(&self, blatt: &BlattId) -> Option<Aufgabe> {
        self.blaetter().into_iter().find(|(_, b)| b == blatt).map(|(aufgabe, _)| aufgabe)
    }

    /// The Gruppe it is given to for a task.
    pub fn zuteilung(&self, aufgabe: Aufgabe) -> Option<&GruppeId> {
        match aufgabe {
            Aufgabe::Verteilen => self.gruppe.as_ref(),
            Aufgabe::Einsammeln => self.einsammeln.as_ref(),
        }
    }
}

/// Who sees a Lauf while it is under way, and may join it. Whoever may start one there can let guests in by a link, whatever this says. Once it has ended
/// everybody who knows the Gebiet sees it: it is part of how far the Aktion is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Join {
    /// Whoever opened it, and who was let in.
    #[serde(alias = "closed")]
    Privat,
    /// The people who work in the Gebiet: those of its Gruppe.
    #[serde(alias = "link")]
    Team,
    /// The people of all Gruppen that work in the same task: in this Lauf they work in its Gebiet too.
    Alle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LaufStatus {
    Active,
    Ended,
}

/// A shared outing: one Gebiet in one task, a clock, the people counted by hand. `houses` is the number of houses that stand completed by a mark
/// made in it, wherever that mark is now (of a Sonderänderung: that have any status from it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lauf {
    pub id: LaufId,
    #[serde(rename = "gebiet")]
    pub blatt: BlattId,
    /// The Gruppe that had the Gebiet for this task when it began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gruppe: Option<GruppeId>,
    /// How many are out now (or were at the end).
    pub persons: u16,
    pub join: Join,
    /// A Sonderänderung: what one person puts right when nobody is out. It stands in the history of the Gebiet on its own, with its houses and its
    /// moment, and is never counted as an outing or as time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sonder: bool,
    pub status: LaufStatus,
    pub started_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
    /// When how many were out, and the pauses ([`Lauf::changes`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uhr: Vec<crate::uhr::Change>,
    /// Whether somebody is still out ([`Lauf::rests_since`]). Absent where silence says nothing: collecting, and what was stored before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regung: Option<crate::regung::Regung>,
    /// Time added afterwards by somebody's guess (ms, "nachgetragen").
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub geschaetzt: u64,
    pub houses: u32,
    /// Who opened it.
    pub by: String,
    pub rev: u64,
}

impl Lauf {
    /// Does a house that got this status in it count for it? Putting something right can also mean that a house is open again.
    pub fn counts(&self, status: Status) -> bool {
        self.sonder || status == Status::Completed
    }

    /// A Sonderänderung that ended without a single change: it is no part of any history.
    pub fn changed_nothing(&self) -> bool {
        self.sonder && self.status == LaufStatus::Ended && self.regung == Some(crate::regung::Regung::new(self.started_at))
    }
}

/// A field note on a house (`h:`), a street piece (`s:`) or a whole Gebiet (`a:<gebiet>`), written in one task. `rev` is the stamp of the latest edit (last writer wins);
/// a deleted note stays as a tombstone so that every device learns of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notiz {
    pub id: NoteId,
    pub key: Key,
    #[serde(rename = "gebiet")]
    pub blatt: BlattId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flag: Option<Flag>,
    pub text: String,
    pub rev: OpId,
    pub deleted: bool,
    pub by: String,
    /// A Sonder-Marker; its hint is the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<Pin>,
}

/// How many marks and notes hang on a Gebiet, in all its tasks. The size of an orphan heap, and what a clean-up must confirm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub marks: u32,
    pub notes: u32,
}

impl std::ops::Add for Counts {
    type Output = Counts;
    fn add(self, more: Counts) -> Counts {
        Counts { marks: self.marks + more.marks, notes: self.notes + more.notes }
    }
}
