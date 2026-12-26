//! Which sheets the screens need: the Gebiet worked in, an open page, the map that shows the houses of many. Each says when it begins and when
//! it is through; the device lets a sheet go when nobody needs it any more.
use super::Core;
use fm_domain::{BlattId, GebietId};
use std::collections::HashMap;

/// How many need each sheet.
#[derive(Default)]
pub struct Holds(HashMap<BlattId, u32>);

impl Holds {
    fn take(&mut self, blatt: &BlattId) {
        *self.0.entry(blatt.clone()).or_default() += 1;
    }

    /// One is through with it. `true`: that was the last.
    fn give(&mut self, blatt: &BlattId) -> bool {
        let left = self.0.get(blatt).map_or(0, |n| n - 1);
        if left > 0 {
            self.0.insert(blatt.clone(), left);
        } else {
            self.0.remove(blatt);
        }
        left == 0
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
        self.hold_others(&[blatt], &[]);
    }

    pub fn close_blatt(self, blatt: &BlattId) {
        self.hold_others(&[], &[blatt]);
    }

    /// Hold these sheets and be through with those, in one step: the views hear of it once.
    pub fn hold_others(self, open: &[&BlattId], close: &[&BlattId]) {
        let _ = self.change(|inner, at| {
            let mut dos = Vec::new();
            for blatt in open {
                inner.holds.take(blatt);
                dos.extend(inner.device.open(blatt, at));
            }
            for blatt in close {
                if inner.holds.give(blatt) {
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
        holds.take(&a);
        holds.take(&a);
        holds.take(&b);
        assert_eq!([holds.give(&a), holds.give(&b), holds.give(&a)], [false, true, true]);
        // (what the app before left open, or a page that outlived its Aktion)
        assert!(holds.give(&a));
    }
}
