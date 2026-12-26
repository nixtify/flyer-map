//! The things an Aktion holds. Revisions (`rev`) count up by one with every change of the thing; marks and notes are last-writer-wins registers
//! stamped with the clock of the device that made them instead.
use crate::{
    blatt::BlattId,
    clock::OpId,
    ids::{LaufId, NoteId},
    key::Key,
    note::{Flag, Pin},
};
use fm_rights::{Aufgabe, Capability, GebietId, GruppeId, Role};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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

/// Whether Members of a Gruppe with these switches may do something: as it is switched, else as the standard of the role has it.
pub(crate) fn is_on(schalter: &BTreeMap<Capability, bool>, capability: Capability) -> bool {
    schalter.get(&capability).copied().unwrap_or_else(|| Role::Member.capabilities().contains(&capability))
}

impl Gruppe {
    /// Is this on for its Members (of [`Capability::OF_A_TEAM`])?
    pub fn lets_members(&self, capability: Capability) -> bool {
        is_on(&self.schalter, capability)
    }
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

/// A piece of the map to work. For each task it is given to a Gruppe of its own, or to none yet: then only the Admin works in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gebiet {
    pub id: GebietId,
    pub art: Art,
    /// The Gruppe that distributes in it (Austeilen only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gruppe: Option<GruppeId>,
    /// The Gruppe that collects in it. Without one it is anybody's to take over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub einsammeln: Option<GruppeId>,
    /// Abholen only: the main area this sub-area lies in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<GebietId>,
    pub name: String,
    pub ring: Ring,
    pub rev: u64,
    /// Who had taken it over before there were Läufe for that ([`World::bring_up_to_date`](crate::World::bring_up_to_date)).
    #[serde(default, rename = "collected", skip_serializing_if = "Option::is_none")]
    pub uebernommen: Option<crate::past::Uebernahme>,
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
/// made in it, wherever that mark is now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lauf {
    pub id: LaufId,
    #[serde(rename = "gebiet")]
    pub blatt: BlattId,
    /// What the lead calls it; without one it goes by its day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The Gruppe that had the Gebiet for this task when it began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gruppe: Option<GruppeId>,
    /// How many are out now (or were at the end).
    pub persons: u16,
    pub join: Join,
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
    /// Since when it is taken back: what was marked in it does not count, until somebody takes that back too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zurueck: Option<u64>,
    /// The sheets some of its houses were handed to: they are taken back there too.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub auch: BTreeSet<BlattId>,
    pub houses: u32,
    /// Collecting: who is at it, and who was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mit: Vec<crate::mit::Mitwirkend>,
    /// Who opened it.
    pub by: String,
    pub rev: u64,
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
    /// A Sondermarker; the text says more.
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
