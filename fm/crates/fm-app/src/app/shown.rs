//! What of the interface is on the screen: which part has room beside the map, and what lies over it.
use super::{
    places::Place,
    state::{Form, Tool, Ui},
};
use leptos::prelude::*;

impl Ui {
    /// A sheet leaves the map in view beside or above it: on a phone only what is looked at on the map, everything else is a page over it.
    pub fn sheet_open(self) -> bool {
        self.place.with_untracked(|p| p.as_ref().is_some_and(|p| p.on_map() || self.form.get_untracked() == Form::Desktop))
    }

    /// The feed stands wide beside the map of a desktop, with the timeline of one Gebiet next to it.
    pub fn spread(self) -> bool {
        self.form.get() == Form::Desktop && self.place.with(|p| p == &Some(Place::Fortschritt))
    }

    /// The list is there to see. On a desktop it steps aside for the feed, and for what was opened from it.
    pub fn list_shown(self) -> bool {
        let feed = || self.place.with(|p| p == &Some(Place::Fortschritt)) || self.trail.with(|t| t.contains(&Place::Fortschritt));
        self.studio.get() && !(self.form.get() == Form::Desktop && feed())
    }

    /// What a finger on the map does now. On a phone a sheet over the map covers the bench and what it says of a mark, so there it only looks.
    pub fn hand(self) -> Tool {
        if self.form.get() == Form::Phone && self.place.with(|p| p.as_ref().is_some_and(Place::on_map)) {
            Tool::Look
        } else {
            self.tool.get()
        }
    }

    /// Something else has the screen: a page, a list, the search, the card of the marker, or work on the map.
    pub fn elsewhere(self) -> bool {
        [self.searching, self.choosing, self.studio].iter().any(|s| s.get()) || self.place.with(Option::is_some) || self.busy()
    }

    /// Marking or drawing: the bench has the bottom of the map.
    pub fn busy(self) -> bool {
        self.working.with(Option::is_some) || self.drawing.with(Option::is_some)
    }

    /// The open place lies over the whole screen: nothing under it can be reached.
    pub fn covered(self) -> bool {
        self.form.get() == Form::Phone && self.place.with(|p| p.as_ref().is_some_and(|p| !p.on_map()))
    }

    /// On a phone a list is a page over the map; not while marking or drawing.
    pub fn listed(self) -> bool {
        self.form.get() == Form::Phone && self.studio.get() && !self.busy()
    }
}
