//! The frame of an Aktion: when it takes place and how its two tasks stand. (Its name is the directory's: it is needed before the Aktion is open.)
use fm_rights::Aufgabe;
use serde::{Deserialize, Serialize};

/// How a task stands. Only in one that runs is anything marked or a Lauf begun; giving Gebiete to Gruppen goes at any time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stand {
    /// This Aktion does without it.
    Aus,
    Geplant,
    #[default]
    Laeuft,
    Abgeschlossen,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aufgabenstand {
    pub stand: Stand,
    /// Since when it runs, or does not (server time, ms).
    pub seit: u64,
}

/// An Aktion that never said otherwise has no time window and both tasks running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rahmen {
    /// The time window (ms): what is planned. It switches nothing on or off by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub von: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bis: Option<u64>,
    pub verteilen: Aufgabenstand,
    pub einsammeln: Aufgabenstand,
    pub rev: u64,
}

impl Aufgabenstand {
    /// How it stands after `stand` was said at `now`. From closed to planned it stays at rest since the same moment.
    pub fn to(self, stand: Stand, now: u64) -> Aufgabenstand {
        let turns = (self.stand == Stand::Laeuft) != (stand == Stand::Laeuft);
        Aufgabenstand { stand, seit: if turns { now } else { self.seit } }
    }
}

impl Rahmen {
    pub fn aufgabe(&self, aufgabe: Aufgabe) -> Aufgabenstand {
        match aufgabe {
            Aufgabe::Verteilen => self.verteilen,
            Aufgabe::Einsammeln => self.einsammeln,
        }
    }

    pub fn runs(&self, aufgabe: Aufgabe) -> bool {
        self.aufgabe(aufgabe).stand == Stand::Laeuft
    }

    /// Whether work done at `at` counts: a phone that was offline still brings what was done before the task was closed.
    pub fn takes(&self, aufgabe: Aufgabe, at: u64) -> bool {
        self.runs(aufgabe) || at <= self.aufgabe(aufgabe).seit
    }
}
