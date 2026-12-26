//! What the way back of the device (a gesture on Android, the arrow of a browser) closes, one step at a time: the list that lies over the map
//! of a phone, an open place and the places that led to it, the card of the marker, the tiles, the search. A dialog says so itself (`ui::Dialog`).
use super::state::Ui;
use crate::platform::back::closes;
use leptos::prelude::*;

pub fn watch(ui: Ui) {
    let one = |open: RwSignal<bool>| closes(Signal::derive(move || usize::from(open.get())), move || open.set(false));
    closes(Signal::derive(move || usize::from(ui.listed())), move || ui.close_list());
    closes(Signal::derive(move || ui.place.with(|p| p.as_ref().map_or(0, |_| 1 + ui.trail.with(Vec::len)))), move || ui.back());
    one(ui.choosing);
    one(ui.menu);
    one(ui.searching);
}
