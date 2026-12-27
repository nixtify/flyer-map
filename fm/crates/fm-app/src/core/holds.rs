//! Which sheets the screens need: the Gebiet worked in, an open page, the map that shows the houses of many. Each says when it begins and when
//! it is through; the device lets a sheet go when nobody needs it any more and it is none of the latest worked with. What is only looked at in
//! passing does not go into the copy that outlives the app: an app that is killed says to nobody that it is through, and its sheets would stay
//! for good.
use super::{Core, Inner};
use fm_client::Do;
use fm_domain::{BlattId, GebietId};
use std::collections::HashMap;

/// Who needs a sheet.
#[derive(Clone, Copy, Default)]
struct Needed {
    /// It is worked in: it is to be there without the network too.
    work: u32,
    /// A page about it is open, which is to be there again too.
    page: u32,
    /// It is looked at together with many others.
    look: u32,
}

impl Needed {
    fn of(&mut self, why: Why) -> &mut u32 {
        match why {
            Why::Work => &mut self.work,
            Why::Page => &mut self.page,
            Why::Look => &mut self.look,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Why {
    Work,
    Page,
    Look,
}

/// So many sheets that were worked in are here at most, the one worked in now among them: who goes back to a Gebiet without the network, also
/// after a restart, finds what was done there. Each is followed like an open one and fetched anew with a snapshot, so they are few.
const STAY: usize = 3;

#[derive(Default)]
pub struct Holds {
    needed: HashMap<BlattId, Needed>,
    /// Worked in before, the latest at the end.
    recent: Vec<BlattId>,
}

impl Holds {
    /// What the app before left in its copy counts as worked in. (Which of them was the latest is not kept.)
    pub fn left<'a>(sheets: impl Iterator<Item = &'a BlattId>) -> Holds {
        Holds { needed: HashMap::new(), recent: sheets.cloned().collect() }
    }

    /// `true`: it was only looked at until now, and is to outlive the app from here on.
    fn take(&mut self, blatt: &BlattId, why: Why) -> bool {
        let before = self.lasting(blatt);
        *self.needed.entry(blatt.clone()).or_default().of(why) += 1;
        if why == Why::Work {
            self.recent.retain(|b| b != blatt);
        }
        !before && self.lasting(blatt)
    }

    /// One is through with it.
    fn give(&mut self, blatt: &BlattId, why: Why) {
        let Some(needed) = self.needed.get_mut(blatt) else { return };
        let count = needed.of(why);
        let worked = why == Why::Work && *count == 1;
        *count = count.saturating_sub(1);
        if needed.work + needed.page + needed.look == 0 {
            self.needed.remove(blatt);
        }
        if worked {
            self.recent.push(blatt.clone());
        }
    }

    /// Does nobody need it, and is it none of the latest?
    fn is_over(&self, blatt: &BlattId) -> bool {
        !self.needed.contains_key(blatt) && !self.recent.contains(blatt)
    }

    /// Those that make room, the oldest first. Only what is `here` takes a place: a Gebiet opened without the network brings nothing, and what is
    /// here could not be fetched again.
    fn outdated(&mut self, here: impl Fn(&BlattId) -> bool) -> Vec<BlattId> {
        let worked = self.needed.iter().filter(|(b, n)| n.work > 0 && here(b)).count();
        let mut over = (worked + self.recent.iter().filter(|b| here(b)).count()).saturating_sub(STAY);
        let goes = |blatt: &mut BlattId| {
            let goes = over > 0 && here(blatt);
            over -= usize::from(goes);
            goes
        };
        self.recent.extract_if(.., goes).collect()
    }

    /// Does it belong into the copy that outlives the app?
    pub fn lasting(&self, blatt: &BlattId) -> bool {
        self.recent.contains(blatt) || self.needed.get(blatt).is_none_or(|needed| needed.work + needed.page > 0)
    }
}

impl Inner {
    /// Let go what is no longer among the latest: when one is through with a Gebiet, and when the sheet of another has come.
    pub(super) fn make_room(&mut self) -> Vec<Do> {
        // (one that is gone, or no longer for this person, is not waited for)
        let opened: Vec<BlattId> = self.device.opened().into_iter().cloned().collect();
        self.holds.recent.retain(|blatt| opened.contains(blatt));
        let outdated = self.holds.outdated(|blatt| self.device.holds_sheet(blatt));
        outdated.iter().filter(|blatt| self.holds.is_over(blatt)).flat_map(|blatt| self.device.close(blatt)).collect()
    }
}

impl Core {
    /// Work in a Gebiet: hold its marks and notes, until as many [`Core::close`] follow, and then as one of the latest.
    pub fn open(self, gebiet: &GebietId) {
        self.hold(&[BlattId::own(gebiet)], &[], Why::Work);
    }

    pub fn close(self, gebiet: &GebietId) {
        self.hold(&[], &[BlattId::own(gebiet)], Why::Work);
    }

    /// Hold the marks and notes while a page about them is open.
    pub fn open_page(self, blatt: &BlattId) {
        self.hold(std::slice::from_ref(blatt), &[], Why::Page);
    }

    pub fn close_page(self, blatt: &BlattId) {
        self.hold(&[], std::slice::from_ref(blatt), Why::Page);
    }

    /// Look at the marks of these many, and be through with those.
    pub fn look_at(self, open: &[BlattId], close: &[BlattId]) {
        self.hold(open, close, Why::Look);
    }

    /// In one step: the views hear of it once.
    fn hold(self, open: &[BlattId], close: &[BlattId], why: Why) {
        let _ = self.change(|inner, at| {
            let mut dos = Vec::new();
            for blatt in open {
                let lasts = inner.holds.take(blatt, why);
                dos.extend(inner.device.open(blatt, at));
                // (one that is here already is not fetched, so nothing else would store it)
                if lasts && inner.device.holds_sheet(blatt) {
                    dos.push(Do::SaveBase);
                }
            }
            for blatt in close {
                inner.holds.give(blatt, why);
                if inner.holds.is_over(blatt) {
                    dos.extend(inner.device.close(blatt));
                }
            }
            dos.extend(inner.make_room());
            ((), dos)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(name: &str) -> BlattId {
        BlattId::own(&GebietId::new(name))
    }

    /// Work in one and be through with it: what goes, when all are here but `lacking`.
    fn work(holds: &mut Holds, name: &str, lacking: &[&str]) -> Vec<BlattId> {
        holds.take(&sheet(name), Why::Work);
        holds.give(&sheet(name), Why::Work);
        holds.outdated(|b| !lacking.iter().any(|n| sheet(n) == *b))
    }

    #[test]
    fn what_is_looked_at_goes_with_the_last_who_needs_it() {
        let a = sheet("a");
        let mut holds = Holds::default();
        holds.take(&a, Why::Look);
        holds.take(&a, Why::Page);
        holds.give(&a, Why::Page);
        assert!(!holds.is_over(&a));
        holds.give(&a, Why::Look);
        assert!(holds.is_over(&a));
        // (a page that outlived its Aktion)
        holds.give(&a, Why::Work);
        assert!(holds.is_over(&a));
    }

    #[test]
    fn the_latest_worked_in_stay_and_the_oldest_goes() {
        let mut holds = Holds::default();
        assert!(["a", "b", "c", "a"].iter().all(|n| work(&mut holds, n, &[]).is_empty()));
        assert!(holds.lasting(&sheet("b")), "it is written into the copy although nobody needs it now");
        // the one worked in now is one of the three, as soon as it is here
        holds.take(&sheet("d"), Why::Work);
        assert!(holds.outdated(|b| *b != sheet("d")).is_empty());
        assert_eq!(holds.outdated(|_| true), [sheet("b")], "a was worked in again since");
    }

    #[test]
    fn a_gebiet_that_brings_nothing_takes_no_place() {
        let mut holds = Holds::left([sheet("x"), sheet("y"), sheet("z")].iter());
        let away = ["p", "q", "r"];
        assert!(away.iter().all(|n| work(&mut holds, n, &away).is_empty()));
        assert!(["x", "y", "z"].iter().all(|n| !holds.is_over(&sheet(n))));
        // they come with the network: now they are the latest
        assert_eq!(holds.outdated(|_| true), [sheet("x"), sheet("y"), sheet("z")]);
    }

    #[test]
    fn pages_opened_meanwhile_do_not_push_out_the_gebiet_worked_in() {
        let mut holds = Holds::default();
        holds.take(&sheet("x"), Why::Work);
        for n in ["a", "b", "c"] {
            holds.take(&sheet(n), Why::Page);
            assert!(holds.lasting(&sheet(n)));
            holds.give(&sheet(n), Why::Page);
            assert!(holds.is_over(&sheet(n)));
        }
        holds.give(&sheet("x"), Why::Work);
        assert!(holds.outdated(|_| true).is_empty() && !holds.is_over(&sheet("x")));
    }

    #[test]
    fn what_is_only_looked_at_does_not_outlive_the_app() {
        let a = sheet("a");
        let mut holds = Holds::default();
        assert!(!holds.take(&a, Why::Look) && !holds.lasting(&a));
        // worked in from now on: the copy is to be written with it, once
        assert!(holds.take(&a, Why::Work) && holds.lasting(&a));
        assert!(!holds.take(&a, Why::Work) && !holds.take(&a, Why::Look));
    }
}
