//! The layers of a mark. What a Lauf overwrites is kept beneath it, one layer per Lauf, so that a whole Lauf can be taken back (and that undone): what
//! counts is the newest layer whose Lauf is not taken back. Layers are ordered by their stamps and by nothing else, so the order in which they arrive does
//! not matter here either. (Only what fell off the end of a full stack can differ: a copy that hears of old events again after a Lauf is gone may still
//! know a layer the others forgot, beneath all that they know.)
use crate::{clock::OpId, ids::LaufId, sheet::Mark, status::Status};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most layers of one mark. What lies deeper is forgotten: whoever takes back five Läufe on one house finds it open.
pub const MAX_LAYERS: usize = 5;

/// What one Lauf (or nobody's) last said about a key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schicht {
    pub status: Status,
    pub op: OpId,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lauf: Option<LaufId>,
    /// Cleaned away or handed over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

/// Whether what was marked in a Lauf counts in a sheet. A register like the marks: the later word stands, so it does not matter whether a mark or the word
/// about its Lauf arrives first. (Ordered by how much it says: `Weg` is the last word.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Geltung {
    /// Taken back, or counted again (`gilt`), by the Lauf of revision `rev`.
    Stand { rev: u64, gilt: bool },
    /// Dropped for good, with every mark the server had put in it. `bis`, its end (ms), is for what comes later: a mark from after it was made in no
    /// Lauf and stays.
    Weg { bis: u64 },
}

/// What was said about the Läufe of a sheet; of most nothing ever is.
pub type Geltungen = BTreeMap<LaufId, Geltung>;

impl Mark {
    pub(crate) fn of(top: Schicht) -> Mark {
        Mark { status: top.status, op: top.op, by: top.by, lauf: top.lauf, removed: top.removed, darunter: Vec::new() }
    }

    /// The other layers, and the one that counts unless nothing does.
    fn into_layers(self) -> Vec<Schicht> {
        let mut layers = self.darunter;
        if !self.op.as_str().is_empty() {
            layers.push(Schicht { status: self.status, op: self.op, by: self.by, lauf: self.lauf, removed: self.removed });
        }
        layers
    }

    /// Everything known about the key laid together, `more` included.
    pub(crate) fn laid_over(self, more: Vec<Schicht>, geltung: &Geltungen) -> Mark {
        let mut layers = self.into_layers();
        layers.extend(more);
        let word = |s: &Schicht| s.lauf.as_ref().and_then(|lauf| geltung.get(lauf));
        layers.retain(|s| !matches!(word(s), Some(Geltung::Weg { .. })));
        layers.sort_by(|a, b| b.op.cmp(&a.op));
        let mut kept: Vec<Schicht> = Vec::new();
        for layer in layers {
            // (what was said in no Lauf is never taken back, a removal least of all: nothing beneath it counts again)
            let cuts = layer.lauf.is_none();
            // (the same edit once more, put in another Lauf by now: it stays where it was first)
            if kept.iter().any(|k| k.op == layer.op) {
                continue;
            }
            if cuts || !kept.iter().any(|k| k.lauf == layer.lauf) {
                kept.push(layer);
            }
            if cuts || kept.len() == MAX_LAYERS {
                break;
            }
        }
        let counts = |s: &Schicht| !matches!(word(s), Some(Geltung::Stand { gilt: false, .. }));
        let top = kept.iter().position(counts).map(|at| kept.remove(at));
        // (nothing counts: like a key nobody has marked, with the oldest stamp there is, so that any edit wins)
        Mark { darunter: kept, ..top.map(Mark::of).unwrap_or_default() }
    }

    /// The same key by itself, as it now counts.
    pub(crate) fn settled(self, geltung: &Geltungen) -> Mark {
        self.laid_over(Vec::new(), geltung)
    }

    pub(crate) fn merged(self, other: Mark, geltung: &Geltungen) -> Mark {
        self.laid_over(other.into_layers(), geltung)
    }

    /// Nothing is known about the key any more.
    pub(crate) fn is_blank(&self) -> bool {
        self.op.as_str().is_empty() && self.darunter.is_empty()
    }

    /// The newest stamp of anything said about the key, whether or not it counts.
    pub(crate) fn newest(&self) -> &OpId {
        self.darunter.iter().map(|s| &s.op).chain([&self.op]).max().unwrap_or(&self.op)
    }

    /// How many layers are kept of the key (what is empty takes no room).
    pub(crate) fn layers(&self) -> usize {
        self.darunter.len() + usize::from(!self.op.as_str().is_empty())
    }

    /// Nothing counts, but there is something that would if its Lauf did.
    pub(crate) fn is_hidden(&self) -> bool {
        self.removed && !self.darunter.is_empty()
    }

    /// Every layer that is not a removal, oldest first.
    pub(crate) fn said(&self) -> Vec<Schicht> {
        let mut layers = self.clone().into_layers();
        layers.retain(|s| !s.removed);
        layers.sort_by(|a, b| a.op.cmp(&b.op));
        layers
    }

    pub(crate) fn has_layer_of(&self, lauf: &LaufId) -> bool {
        self.lauf.as_ref() == Some(lauf) || self.darunter.iter().any(|s| s.lauf.as_ref() == Some(lauf))
    }
}

/// A key nobody has marked.
impl Default for Mark {
    fn default() -> Mark {
        Mark { status: Status::Open, op: OpId::new(""), by: String::new(), lauf: None, removed: true, darunter: Vec::new() }
    }
}
