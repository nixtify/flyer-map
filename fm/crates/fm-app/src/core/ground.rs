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

    /// Statuses for the tiles made from now on.
    pub fn mark(&self, houses: &[u8], streets: &[u8]) {
        derive::mark(self.place, houses, streets);
    }

    /// Have the map draw these Gebiete and no other. It asks for its tiles afterwards.
    pub fn show<'a>(grounds: impl IntoIterator<Item = &'a Ground>) {
        derive::show(&grounds.into_iter().map(|g| g.place).collect::<Vec<_>>());
    }
}

impl Drop for Ground {
    fn drop(&mut self) {
        derive::lift(self.place);
    }
}
