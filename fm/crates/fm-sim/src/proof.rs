//! What must hold once everything has come to rest, whatever happened before.
use crate::Sim;
use fm_domain::{BlattId, Mark, Sheet, World};
use fm_testkit::admin;
use std::collections::{BTreeMap, BTreeSet};

/// What a device shows, next to the truth: it keeps what was deleted as a tombstone, of which the server names only what a Lauf still needs.
fn without_forgotten(world: &World, truth: &World) -> World {
    let mut world = world.clone();
    world.gruppen.retain(|id, h| !h.deleted || truth.gruppen.contains_key(id));
    world.gebiete.retain(|id, h| !h.deleted || truth.gebiete.contains_key(id));
    // (nor does it say which Läufe are gone)
    world.laeufe_weg.clear();
    world
}

/// No edit lies in two Läufe, however often it came: it could be taken back in one and count in the other.
fn nothing_is_twice(g: &BlattId, sheet: &Sheet, run: &str) {
    for (key, mark) in &sheet.marks {
        let ops: Vec<_> = mark.darunter.iter().map(|s| &s.op).chain([&mark.op]).collect();
        assert_eq!(ops.iter().collect::<BTreeSet<_>>().len(), ops.len(), "{run}: the mark on {key} in {g}: {mark:?}");
    }
}

impl Sim {
    /// Every phone shows exactly what the server would show its person, and no edit a person saw take effect is lost. Returns how many marks of each
    /// phone stand on the server (or lost to a newer one). To be called after [`Sim::settle`].
    pub fn prove(&mut self, run: &str) -> Vec<usize> {
        for p in 0..self.phones.len() {
            if !self.phones[p].device.is_shut() {
                self.shows_the_truth(p, run);
            }
        }
        let marked: BTreeSet<BlattId> = self.phones.iter().flat_map(|phone| phone.made.keys().map(|(g, _)| g.clone())).collect();
        let held: BTreeMap<BlattId, Sheet> = marked.into_iter().map(|g| (g.clone(), self.true_sheet(&admin(), &g).unwrap_or_default())).collect();
        held.iter().for_each(|(g, sheet)| nothing_is_twice(g, sheet, run));
        (0..self.phones.len()).map(|p| self.nothing_is_lost(p, &held, run)).collect()
    }

    fn shows_the_truth(&mut self, p: usize, run: &str) {
        let who = self.phones[p].who.clone();
        let name = format!("{run}, phone {p} ({})", who.principal);
        let truth = self.truth(&who);
        assert_eq!(without_forgotten(self.phones[p].device.world(), &truth), truth, "{name}: the world");
        let opened: Vec<BlattId> = self.phones[p].device.opened().into_iter().cloned().collect();
        for g in &opened {
            match self.true_sheet(&who, g) {
                Ok(sheet) => assert_eq!(self.phones[p].device.sheet(g), Some(sheet), "{name}: the sheet of {g}"),
                Err(_) => assert_eq!(self.phones[p].device.sheet(g), None, "{name}: holds {g}, which it may not read"),
            }
            assert_eq!(self.phones[p].device.notes(g), self.phones[p].device.sheet(g).map(|s| s.notes), "{name}: the notes of {g} on their own");
        }
        for g in &self.phones[p].open.clone() {
            assert!(self.true_sheet(&who, g).is_err() || opened.contains(g), "{name}: opened {g} and does not hold it");
        }
        let readable: Vec<BlattId> = self.server.snapshot(&who, self.now).map(|s| s.tallies.into_keys().collect()).unwrap_or_default();
        for g in &readable {
            assert_eq!(self.phones[p].device.tally(g), self.server.tally(g), "{name}: how far {g} is");
        }
    }

    /// The server holds every edit, or something newer that came from elsewhere. Of somebody who is out for good, what nobody took is still on their
    /// phone, should they be let in again.
    fn nothing_is_lost(&self, p: usize, sheets: &BTreeMap<BlattId, Sheet>, run: &str) -> usize {
        let mut stand = 0;
        let phone = &self.phones[p];
        for ((g, key), (op, status)) in &phone.made {
            let sheet = &sheets[g];
            if self.went_with_its_lauf(sheet, g, key, op) {
                continue;
            }
            // (what is newer can be of a Lauf that is taken back: then it lies beneath)
            let newest = |held: &Mark| held.darunter.iter().map(|s| &s.op).chain([&held.op]).max() >= Some(op);
            let held = sheet.marks.get(key).filter(|held| newest(held));
            if held.is_none() && phone.device.is_shut() && phone.still_waits(g, key, op) {
                continue;
            }
            let lost = format!("{run}, phone {p}: the mark on {key} in {g} stamped {op} is lost");
            let Some(held) = held else { panic!("{lost} (the server holds {:?})", sheet.marks.get(key).map(|m| &m.op)) };
            // (a newer stamp can be the person's own: a mark of theirs handed over from another Gebiet)
            assert!(held.op != *op || held.status == *status && !held.removed, "{lost} (the stamp is there, the status is not)");
            stand += 1;
        }
        stand
    }
}
