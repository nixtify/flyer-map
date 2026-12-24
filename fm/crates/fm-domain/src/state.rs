//! What an event means for the state: the world, or the sheet it is about. This is the function both sides share.
use crate::{
    blatt::BlattId,
    event::{Entry, Event},
    model::Counts,
    sheet::Sheet,
    world::World,
};
use std::collections::BTreeMap;

/// The sheets someone holds, by task and Gebiet. The server holds those in use and loads the one a command is about before it judges it; a device holds those of the
/// Gebiete it has opened. An event about a sheet that is not held is skipped: whoever opens the Gebiet later gets the sheet as it then is.
pub trait Sheets {
    fn get(&self, blatt: &BlattId) -> Option<&Sheet>;
    fn get_mut(&mut self, blatt: &BlattId) -> Option<&mut Sheet>;
    /// How much a sheet holds, for telling what a deleted Gebiet leaves behind.
    fn counts(&self, blatt: &BlattId) -> Option<Counts> {
        self.get(blatt).map(Sheet::counts)
    }
}

impl Sheets for BTreeMap<BlattId, Sheet> {
    fn get(&self, blatt: &BlattId) -> Option<&Sheet> {
        BTreeMap::get(self, blatt)
    }
    fn get_mut(&mut self, blatt: &BlattId) -> Option<&mut Sheet> {
        BTreeMap::get_mut(self, blatt)
    }
}

/// Apply one event that `by` caused. Applying the same event again changes nothing.
pub fn apply_event(world: &mut World, sheets: &mut impl Sheets, by: &str, event: &Event) {
    if world.apply(event) {
        return;
    }
    if let Some(sheet) = event.sheet().and_then(|blatt| sheets.get_mut(blatt)) {
        sheet.apply(by, event);
    }
}

/// Apply one entry of the log.
pub fn apply(world: &mut World, sheets: &mut impl Sheets, entry: &Entry) {
    apply_event(world, sheets, &entry.by, &entry.event);
}
