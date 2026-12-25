//! "Gebiet fertig": somebody says that a Gebiet is done in one task as a whole, whether or not a single house is marked. It changes no mark.
use crate::{
    blatt::BlattId,
    model::{Gebiet, LaufStatus},
    world::World,
};
use fm_rights::{Aufgabe, LaufId};
use serde::{Deserialize, Serialize};

/// That it was said. By whom is not kept here: it was those out with `laeufe`, or, when there are none, whoever runs things there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fertig {
    pub at: u64,
    /// The Läufe that ended with it: they go on when it is taken back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub laeufe: Vec<LaufId>,
    /// How long it took, by somebody's guess, where no Lauf says so (ms; 0: nobody said).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub geschaetzt: u64,
}

/// How a Gebiet stands for those who collect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sammelstand {
    /// Anybody may take it over.
    Frei,
    /// Somebody is at it: one can join them.
    Uebernommen,
    /// Done, by what somebody said of the whole.
    Fertig,
}

impl World {
    /// `None` for a Gebiet nobody collects in.
    pub fn sammelstand(&self, gebiet: &Gebiet) -> Option<Sammelstand> {
        let blatt = gebiet.blatt(Aufgabe::Einsammeln)?;
        Some(if self.fertig.contains_key(&blatt) {
            Sammelstand::Fertig
        } else if self.is_under_way(&blatt) {
            Sammelstand::Uebernommen
        } else {
            Sammelstand::Frei
        })
    }

    /// Is a Lauf running in this sheet?
    pub(crate) fn is_under_way(&self, blatt: &BlattId) -> bool {
        self.laeufe.values().any(|l| l.status == LaufStatus::Active && l.blatt == *blatt)
    }
}
