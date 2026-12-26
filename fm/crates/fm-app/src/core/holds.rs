//! Which sheets the screens need: the Gebiet worked in, an open page, the map that shows the houses of many. Each says when it begins and when
//! it is through; the device lets a sheet go when nobody needs it any more and the server has what was marked in it. What is only looked at in passing does not go into the copy that
//! outlives the app: an app that is killed says to nobody that it is through, and its sheets would stay for good.
use super::Core;
use fm_client::Do;
use fm_domain::{BlattId, GebietId};
use std::collections::HashMap;

/// Who needs a sheet.
#[derive(Clone, Copy, Default)]
struct Needed {
    /// It is worked with: it is to be there without the network too.
    work: u32,
    /// It is looked at together with many others.
    look: u32,
}

impl Needed {
    fn of(&mut self, why: Why) -> &mut u32 {
        match why {
            Why::Work => &mut self.work,
            Why::Look => &mut self.look,
        }
    }
}

#[derive(Clone, Copy)]
enum Why {
    Work,
    Look,
}

#[derive(Default)]
pub struct Holds(HashMap<BlattId, Needed>);

impl Holds {
    /// `true`: it was only looked at until now, and is to outlive the app from here on.
    fn take(&mut self, blatt: &BlattId, why: Why) -> bool {
        let before = self.lasting(blatt);
        *self.0.entry(blatt.clone()).or_default().of(why) += 1;
        !before && self.lasting(blatt)
    }

    /// One is through with it. `true`: that was the last.
    fn give(&mut self, blatt: &BlattId, why: Why) -> bool {
        let Some(needed) = self.0.get_mut(blatt) else { return true };
        let count = needed.of(why);
        *count = count.saturating_sub(1);
        let last = needed.work + needed.look == 0;
        if last {
            self.0.remove(blatt);
        }
        last
    }

    /// Does it belong into the copy that outlives the app?
    pub fn lasting(&self, blatt: &BlattId) -> bool {
        self.0.get(blatt).is_none_or(|needed| needed.work > 0)
    }
}

impl Core {
    /// Hold the marks and notes of a Gebiet, until as many [`Core::close`] follow.
    pub fn open(self, gebiet: &GebietId) {
        self.open_blatt(&BlattId::own(gebiet));
    }

    pub fn close(self, gebiet: &GebietId) {
        self.close_blatt(&BlattId::own(gebiet));
    }

    pub fn open_blatt(self, blatt: &BlattId) {
        self.hold(std::slice::from_ref(blatt), &[], Why::Work);
    }

    pub fn close_blatt(self, blatt: &BlattId) {
        self.hold(&[], std::slice::from_ref(blatt), Why::Work);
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
                if inner.holds.give(blatt, why) {
                    dos.extend(inner.device.close(blatt));
                }
            }
            ((), dos)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_goes_with_the_last_who_needs_it() {
        let (a, b) = (BlattId::own(&GebietId::new("a")), BlattId::own(&GebietId::new("b")));
        let mut holds = Holds::default();
        holds.take(&a, Why::Work);
        holds.take(&a, Why::Look);
        holds.take(&b, Why::Look);
        assert_eq!([holds.give(&a, Why::Work), holds.give(&b, Why::Look), holds.give(&a, Why::Look)], [false, true, true]);
        // (what the app before left open, or a page that outlived its Aktion)
        assert!(holds.give(&a, Why::Work));
    }

    #[test]
    fn what_is_only_looked_at_does_not_outlive_the_app() {
        let a = BlattId::own(&GebietId::new("a"));
        let mut holds = Holds::default();
        // (left by the app before: the Gebiet that was worked in last)
        assert!(holds.lasting(&a));
        assert!(!holds.take(&a, Why::Look) && !holds.lasting(&a));
        // worked in from now on: the copy is to be written with it, once
        assert!(holds.take(&a, Why::Work) && holds.lasting(&a));
        assert!(!holds.take(&a, Why::Work) && !holds.take(&a, Why::Look));
        holds.give(&a, Why::Work);
        holds.give(&a, Why::Work);
        assert!(!holds.lasting(&a));
    }
}
