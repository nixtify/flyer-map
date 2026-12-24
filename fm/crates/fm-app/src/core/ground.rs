//! An opened Gebiet: its houses and streets here, for the tools and lists; laid out on the background thread, for the map.
use super::derive;
use fm_field::{Field, Index};

pub struct Ground {
    pub field: Field,
    pub index: Index,
    /// Where it is laid out on the background thread.
    pub place: u32,
}

impl Ground {
    pub(super) fn new(place: u32, field: Field) -> Ground {
        Ground { index: Index::new(&field), field, place }
    }

    /// Have the map draw this Gebiet alone, in these statuses (in the order of the field). It asks for its tiles afterwards.
    pub fn show(&self, houses: &[u8], streets: &[u8]) {
        self.mark(houses, streets);
        derive::show(&[self.place]);
    }

    /// Statuses for the tiles made from now on.
    pub fn mark(&self, houses: &[u8], streets: &[u8]) {
        derive::mark(self.place, houses, streets);
    }

    /// Have the map draw no Gebiet.
    pub fn show_none() {
        derive::show(&[]);
    }
}

impl Drop for Ground {
    fn drop(&mut self) {
        derive::lift(self.place);
    }
}
