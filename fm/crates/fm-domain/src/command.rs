//! What a device asks of the Aktion. Every command carries a [`CommandId`]: sent twice, it happens once. The `*In` structs are what a device says
//! about a thing; what the server adds (who, when, the revision) is in `model`.
use crate::{
    blatt::BlattId,
    clock::OpId,
    ids::{CommandId, LaufId, NoteId},
    key::Key,
    model::{Art, Counts, Gebiet, Gruppe, Join, Ring},
    note::{Flag, Pin},
    rahmen::{Rahmen, Stand},
    status::Status,
    uhr::Change,
};
use fm_rights::{Capability, GebietId, GruppeId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Command {
    pub cid: CommandId,
    pub body: Body,
}

/// One edit of a mark: "this key has this status", stamped by the clock of the device (its id is also the position in the race).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkIn {
    pub key: Key,
    pub status: Status,
    pub op: OpId,
    /// The Lauf the person was in when they made it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lauf: Option<LaufId>,
    /// Added after the end of that Lauf ("nachgetragen"): it counts for it, and says nothing about its time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nachtrag: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteIn {
    pub id: NoteId,
    pub key: Key,
    #[serde(rename = "gebiet")]
    pub blatt: BlattId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flag: Option<Flag>,
    pub text: String,
    /// The stamp of this edit; the newest wins. A note is deleted by sending it again with `deleted` and a newer stamp.
    pub rev: OpId,
    #[serde(default)]
    pub deleted: bool,
    /// A Sondermarker; the text says more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<Pin>,
}

/// Create (`base_rev` 0) or change (`base_rev` is the revision the edit was made on) a Gruppe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GruppeIn {
    pub id: GruppeId,
    pub name: String,
    pub color: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u16>,
    /// The switches for its Members, all of them; absent: they stay as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schalter: Option<BTreeMap<Capability, bool>>,
    pub base_rev: u64,
}

impl GruppeIn {
    /// The Gruppe as it is: what an edit of it starts from.
    pub fn of(g: &Gruppe) -> GruppeIn {
        GruppeIn { id: g.id.clone(), name: g.name.clone(), color: g.color, size: g.size, schalter: None, base_rev: g.rev }
    }
}

/// The frame of the Aktion as it shall be, made on the revision `base_rev` (0: it was never set).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RahmenIn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub von: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bis: Option<u64>,
    pub verteilen: Stand,
    pub einsammeln: Stand,
    pub base_rev: u64,
}

impl RahmenIn {
    /// The frame as it is: what an edit of it starts from.
    pub fn of(r: &Rahmen) -> RahmenIn {
        RahmenIn { von: r.von, bis: r.bis, verteilen: r.verteilen.stand, einsammeln: r.einsammeln.stand, base_rev: r.rev }
    }
}

/// Create (`base_rev` 0) or change a Gebiet. What it is for (`art`) never changes after creation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GebietIn {
    pub id: GebietId,
    pub art: Art,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gruppe: Option<GruppeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub einsammeln: Option<GruppeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<GebietId>,
    pub name: String,
    pub ring: Ring,
    pub base_rev: u64,
}

impl GebietIn {
    /// The Gebiet as it is: what an edit of it starts from.
    pub fn of(g: &Gebiet) -> GebietIn {
        GebietIn {
            id: g.id.clone(),
            art: g.art,
            gruppe: g.gruppe.clone(),
            einsammeln: g.einsammeln.clone(),
            parent: g.parent.clone(),
            name: g.name.clone(),
            ring: g.ring.clone(),
            base_rev: g.rev,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaufIn {
    pub id: LaufId,
    #[serde(rename = "gebiet")]
    pub blatt: BlattId,
    pub persons: u16,
    pub join: Join,
    /// When it began, by the server's clock as the device knows it (ms): a device can have been offline. Likewise in the other commands of a Lauf.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}

/// Take a Gebiet over to collect in it, or join those who did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectIn {
    pub gebiet: GebietId,
    /// The Lauf that begins, if none is under way there. (Absent in what a device kept from before Läufe said who collects: refused.)
    #[serde(default = "no_lauf")]
    pub lauf: LaufId,
    /// How many people are out with this device.
    #[serde(default)]
    pub persons: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}

fn no_lauf() -> LaufId {
    LaufId::new("")
}

/// A Gebiet is done in one task as a whole, or that is taken back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FertigIn {
    #[serde(rename = "gebiet")]
    pub blatt: BlattId,
    pub fertig: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    /// How long it took, by a guess, when nobody was out with a Lauf (ms).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub geschaetzt: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum Body {
    /// Edits of marks in one Gebiet and task. The right to mark is decided once for the sheet; each mark is judged on its own.
    Marks {
        #[serde(rename = "gebiet")]
        blatt: BlattId,
        marks: Vec<MarkIn>,
    },
    /// Write or delete a note.
    Note {
        note: NoteIn,
    },
    /// Set the time window and the tasks of the Aktion.
    Rahmen {
        rahmen: RahmenIn,
    },
    Gruppe {
        gruppe: GruppeIn,
    },
    GruppeRemove {
        id: GruppeId,
        base_rev: u64,
    },
    Gebiet {
        gebiet: GebietIn,
    },
    /// Delete a Gebiet. Its marks and notes stay as orphans (counted in the answer) until a `Cleanup` removes them.
    GebietRemove {
        id: GebietId,
        base_rev: u64,
    },
    Collect(CollectIn),
    /// Stop collecting in a Gebiet, for oneself. When the last has left it is free. (Who runs the Aktion frees it with `RunEnd`.)
    Release {
        gebiet: GebietId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<u64>,
    },
    Fertig(FertigIn),
    RunStart {
        run: LaufIn,
    },
    /// Change what is counted by hand (`persons`), who may join, or pause and go on; what is absent stays.
    RunUpdate {
        id: LaufId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        persons: Option<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        join: Option<Join>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paused: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<u64>,
    },
    RunEnd {
        id: LaufId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<u64>,
    },
    /// Go on with an ended Lauf (FEATURES.md D1, "nachtragen"): it runs again, and the time in between was a pause. Only within a day of its end.
    RunResume {
        id: LaufId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<u64>,
    },
    /// Put the clock of a Lauf right: all its changes anew, and its end if it has ended. `seen` is the clock the person was shown.
    RunCorrect {
        id: LaufId,
        seen: Vec<Change>,
        uhr: Vec<Change>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ended_at: Option<u64>,
    },
    /// How long people were out in an ended Lauf beyond what its clock knows, by somebody's guess (ms; 0 takes it back).
    RunEstimate {
        id: LaufId,
        ran: u64,
    },
    /// Give a Lauf a name, or none.
    RunRename {
        id: LaufId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// Take an ended Lauf back as a whole (`gilt` false): each house goes back to what was said about it otherwise. Or let it count again.
    RunWithdraw {
        id: LaufId,
        gilt: bool,
    },
    /// Delete an ended Lauf. What was marked in it stays as part of the sheet (`gilt`), or is gone for good, whether the Lauf was taken back before or not.
    /// `ended_at` is the end the person saw: somebody may have gone on with it since, and then more would go than they agreed to.
    RunRemove {
        id: LaufId,
        gilt: bool,
        ended_at: Option<u64>,
    },
    /// Remove marks and notes of a Gebiet for good, in all its tasks (tombstones remain). Without `keys`: every orphan of a deleted Gebiet; with `keys`: those of a
    /// live or deleted Gebiet. `expect` must equal what would be removed: the person has seen the numbers and agreed to them.
    Cleanup {
        gebiet: GebietId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keys: Option<Vec<Key>>,
        expect: Counts,
    },
    /// Pin the pieces of map a Gebiet uses (made by the device of whoever may draw it). Exactly the cells its outline needs, each once.
    MapPin {
        gebiet: GebietId,
        base_rev: u64,
        map: crate::map::MapPins,
    },
    /// Give the marks and notes on `keys` that are in `from` (alive or deleted) to `to`: a Gebiet that was reshaped or drawn again keeps its progress,
    /// in every task.
    Move {
        from: GebietId,
        to: GebietId,
        keys: Vec<Key>,
    },
}

impl Body {
    /// Say when it happens, if it matters and is not said yet: the clock of a Lauf goes by the moment on the device, not by when the server hears.
    pub fn happens_at(&mut self, now: u64) {
        match self {
            Body::RunStart { run: LaufIn { at, .. } }
            | Body::RunUpdate { at, .. }
            | Body::RunEnd { at, .. }
            | Body::RunResume { at, .. }
            | Body::Collect(CollectIn { at, .. })
            | Body::Release { at, .. }
            | Body::Fertig(FertigIn { at, .. }) => {
                at.get_or_insert(now);
            }
            _ => {}
        }
    }

    /// A short stable name, for counters and logs (no data in it).
    pub fn kind(&self) -> &'static str {
        match self {
            Body::Marks { .. } => "marks",
            Body::Note { .. } => "note",
            Body::Rahmen { .. } => "rahmen",
            Body::Gruppe { .. } => "gruppe",
            Body::GruppeRemove { .. } => "gruppe-remove",
            Body::Gebiet { .. } => "gebiet",
            Body::GebietRemove { .. } => "gebiet-remove",
            Body::Collect(..) => "collect",
            Body::Release { .. } => "release",
            Body::Fertig(..) => "fertig",
            Body::RunStart { .. } => "run-start",
            Body::RunUpdate { .. } => "run-update",
            Body::RunEnd { .. } => "run-end",
            Body::RunResume { .. } => "run-resume",
            Body::RunCorrect { .. } => "run-correct",
            Body::RunEstimate { .. } => "run-estimate",
            Body::RunRename { .. } => "run-rename",
            Body::RunWithdraw { .. } => "run-withdraw",
            Body::RunRemove { .. } => "run-remove",
            Body::Cleanup { .. } => "cleanup",
            Body::Move { .. } => "move",
            Body::MapPin { .. } => "map-pin",
        }
    }
}
