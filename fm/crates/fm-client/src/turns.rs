//! Which sheets changed, and when: a number per sheet that moves with every change of a status in it. The map shows the houses of many Gebiete at
//! once, and looks again only at those that moved.
use fm_domain::{BlattId, Key, MarkIn};
use std::collections::BTreeMap;

type Marks = BTreeMap<BlattId, BTreeMap<Key, MarkIn>>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Turns {
    now: u64,
    /// The last time all of them moved, and since then each.
    all: u64,
    each: BTreeMap<BlattId, u64>,
}

impl Turns {
    pub fn one(&mut self, blatt: &BlattId) {
        self.now += 1;
        self.each.insert(blatt.clone(), self.now);
    }

    pub fn all(&mut self) {
        self.now += 1;
        self.all = self.now;
        self.each.clear();
    }

    pub fn of(&self, blatt: &BlattId) -> u64 {
        self.each.get(blatt).copied().unwrap_or(self.all)
    }

    /// The pending marks are others now.
    pub fn follow(&mut self, before: &Marks, after: &Marks) {
        for blatt in before.keys().chain(after.keys().filter(|b| !before.contains_key(*b))) {
            if before.get(blatt) != after.get(blatt) {
                self.one(blatt);
            }
        }
    }
}
