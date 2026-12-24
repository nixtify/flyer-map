//! The clock of a Lauf: how long it ran and how many people were out, from the moments at which either changed. Nothing ticks and nothing is added up:
//! what a screen shows now and what is counted a year later is worked out from the same few moments, so a restart or a day without a network
//! loses no time.
use crate::{limits::MAX_PERSONS, model::Lauf};
use serde::{Deserialize, Serialize};

/// From `at` on (server time, ms) this many people are out, or the Lauf pauses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub at: u64,
    pub persons: u16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
}

/// The clock with this said for `at`: from then on so many people, or paused or not (what is absent stays as it is). It may be said late, by a phone
/// that was offline, when others have changed the clock since: it then holds until the next change of the same thing, and theirs stay.
pub fn said_at(mut changes: Vec<Change>, at: u64, persons: Option<u16>, paused: Option<bool>) -> Vec<Change> {
    let Some(start) = changes.first().map(|c| c.at) else { return changes };
    let at = at.max(start);
    let next = changes.partition_point(|c| c.at <= at);
    let before = changes[next - 1];
    let from = if before.at == at { next - 1 } else { next };
    if from == next {
        changes.insert(next, Change { at, ..before });
    }
    if let Some(persons) = persons {
        changes[from..].iter_mut().take_while(|c| c.persons == before.persons).for_each(|c| c.persons = persons);
    }
    if let Some(paused) = paused {
        changes[from..].iter_mut().take_while(|c| c.paused == before.paused).for_each(|c| c.paused = paused);
    }
    changes.dedup_by_key(|c| (c.persons, c.paused));
    changes
}

/// The clock with `by` people more (or fewer) from `at` on: they came, or went. What others have said since stays, and counts them too. Whoever was
/// there before it began moves the beginning.
pub fn moved_at(mut changes: Vec<Change>, at: u64, by: i32) -> Vec<Change> {
    let Some(start) = changes.first().copied() else { return changes };
    if at < start.at {
        changes.insert(0, Change { at, persons: 0, paused: false });
    }
    let next = changes.partition_point(|c| c.at <= at);
    let before = changes[next - 1];
    let from = if before.at == at { next - 1 } else { next };
    if from == next {
        changes.insert(next, Change { at, ..before });
    }
    for change in &mut changes[from..] {
        change.persons = i32::from(change.persons).saturating_add(by).clamp(0, i32::from(MAX_PERSONS)) as u16;
    }
    changes.dedup_by_key(|c| (c.persons, c.paused));
    changes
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

    /// The clock as it counts until `now` (or the end): what people said, and a pause wherever nobody showed a sign ([`crate::regung`]). This is what a
    /// person is shown, and what they put right.
    pub fn clock(&self, now: u64) -> Vec<Change> {
        let said = self.changes();
        let Some(regung) = &self.regung else { return said };
        let silences: Vec<(u64, u64)> = regung.silences_until(self.ended_at.unwrap_or(now)).collect();
        let mut at: Vec<u64> = said.iter().map(|c| c.at).chain(silences.iter().flat_map(|(from, to)| [*from, *to])).filter(|at| *at >= said[0].at).collect();
        at.sort_unstable();
        at.dedup();
        let state = |at: u64| {
            let said = said[said.partition_point(|c| c.at <= at) - 1];
            Change { at, paused: said.paused || silences.iter().any(|(from, to)| (*from..*to).contains(&at)), ..said }
        };
        let mut clock: Vec<Change> = at.into_iter().map(state).collect();
        clock.dedup_by_key(|c| (c.persons, c.paused));
        clock
    }

    /// The stretches that count until `now` (or the end), oldest first: from, to, and how many were out. No pause is one, nor what is said for after the end.
    pub fn stretches(&self, now: u64) -> Vec<(u64, u64, u16)> {
        let end = self.ended_at.unwrap_or(now);
        let clock = self.clock(now);
        let until = clock.iter().skip(1).map(|c| c.at.min(end)).chain([end]);
        clock.iter().zip(until).filter(|(c, to)| !c.paused && *to > c.at).map(|(c, to)| (c.at, to, c.persons)).collect()
    }

    /// How long it ran until `now` (or its end), pauses left out, and what that makes for all the people together (both ms), with what was added by guess.
    pub fn time(&self, now: u64) -> LaufTime {
        let mut time = LaufTime { ran: self.geschaetzt, persons: self.geschaetzt * u64::from(self.persons), geschaetzt: self.geschaetzt };
        for (from, to, persons) in self.stretches(now) {
            time.ran += to - from;
            time.persons += (to - from) * u64::from(persons);
        }
        time
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LaufTime {
    pub ran: u64,
    /// The time of every person added together (Personenstunden).
    pub persons: u64,
    /// How much of `ran` somebody guessed afterwards.
    pub geschaetzt: u64,
}
