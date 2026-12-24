//! Whether anybody is still out with a Lauf. When verteilt wird, an hour in which no house and no street changes is no time that counts: the Lauf rests
//! from the last change on, and the next one wakes it. Nothing ticks here either: kept are the last sign of somebody and the longer silences before it, and
//! the order in which the signs arrive does not matter (a phone may have been offline).
use crate::model::{Lauf, LaufStatus};
use serde::{Deserialize, Serialize};

/// A silence longer than this is a pause (ms). (An hour: the owner's word, 2026-12-24.)
pub const RESTS_AFTER_MS: u64 = 60 * 60 * 1000;
/// A Lauf nobody has shown a sign in for this long is over (ms). As long as a guest can be let in for.
pub const FORGOTTEN_AFTER_MS: u64 = fm_rights::GUEST_MS;
/// The most silences kept of one Lauf; it would take days of coming and going.
const MAX_SILENCES: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regung {
    /// The last sign of somebody (server time, ms).
    pub last: u64,
    /// The silences before it, from and to, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silences: Vec<(u64, u64)>,
}

impl Regung {
    pub fn new(at: u64) -> Regung {
        Regung { last: at, silences: Vec::new() }
    }

    /// Somebody did something at `at`.
    pub fn sign(&mut self, at: u64) {
        let long = |from: u64, to: u64| to - from > RESTS_AFTER_MS;
        if at >= self.last {
            if long(self.last, at) && self.silences.len() < MAX_SILENCES {
                self.silences.push((self.last, at));
            }
            self.last = at;
        } else if let Some(within) = self.silences.iter().position(|(from, to)| (*from..*to).contains(&at)) {
            let (from, to) = self.silences[within];
            self.silences.splice(within..=within, [(from, at), (at, to)].into_iter().filter(|(from, to)| long(*from, *to)));
        }
    }

    /// Since when it is silent, if that was long enough by `end`.
    pub fn silent_since(&self, end: u64) -> Option<u64> {
        (end.saturating_sub(self.last) > RESTS_AFTER_MS).then_some(self.last)
    }

    /// Every silence until `end`.
    pub(crate) fn silences_until(&self, end: u64) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.silences.iter().copied().chain(self.silent_since(end).map(|from| (from, end)))
    }
}

impl Lauf {
    /// Since when nobody has changed anything, if the Lauf is under way and rests for that reason.
    pub fn rests_since(&self, now: u64) -> Option<u64> {
        self.regung.as_ref().filter(|_| self.status == LaufStatus::Active)?.silent_since(now)
    }

    /// When it is over because nobody has shown a sign for so long, if that is so by now.
    pub(crate) fn forgotten(&self, now: u64) -> Option<u64> {
        let over = self.regung.as_ref().filter(|_| self.status == LaufStatus::Active)?.last + FORGOTTEN_AFTER_MS;
        (over <= now).then_some(over)
    }

    /// Something was done in it at `at`. Says whether that is news. (What is added after its end says nothing about its time.)
    pub(crate) fn sign(&mut self, at: u64) -> bool {
        if self.ended_at.is_some_and(|end| at > end) {
            return false;
        }
        let Some(regung) = &mut self.regung else { return false };
        let before = regung.clone();
        regung.sign(at);
        *regung != before
    }
}
