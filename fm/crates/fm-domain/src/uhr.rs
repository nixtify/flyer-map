//! The clock of a Lauf: how long it ran and how many people were out, from the moments at which either changed. Nothing ticks and nothing is added up:
//! what a screen shows now and what is counted a year later is worked out from the same few moments, so a restart or a day without a network
//! loses no time.
use crate::model::Lauf;
use serde::{Deserialize, Serialize};

/// From `at` on (server time, ms) this many people are out, or the Lauf pauses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub at: u64,
    pub persons: u16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
}

impl Lauf {
    /// The changes, oldest first, beginning with the start. A Lauf stored before there was a clock ran through with the people it names.
    pub fn changes(&self) -> Vec<Change> {
        if self.uhr.is_empty() {
            return vec![Change { at: self.started_at, persons: self.persons, paused: false }];
        }
        self.uhr.clone()
    }

    pub fn is_paused(&self) -> bool {
        self.uhr.last().is_some_and(|c| c.paused)
    }

    /// How long it ran until `now` (or its end), pauses left out, and what that makes for all the people together (both ms).
    pub fn time(&self, now: u64) -> LaufTime {
        let end = self.ended_at.unwrap_or(now);
        let changes = self.changes();
        let until = changes.iter().skip(1).map(|c| c.at).chain([end]);
        let mut time = LaufTime::default();
        for (from, to) in changes.iter().zip(until).filter(|(c, _)| !c.paused) {
            let ms = to.min(end).saturating_sub(from.at);
            time.ran += ms;
            time.persons += ms * u64::from(from.persons);
        }
        time
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LaufTime {
    pub ran: u64,
    /// The time of every person added together (Personenstunden).
    pub persons: u64,
}
