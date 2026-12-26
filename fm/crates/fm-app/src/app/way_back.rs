//! What the way back of the device (a gesture on Android, the arrow of a browser) takes back, one step at a time: work on the map, the list
//! that lies over the map of a phone, an open place and the places that led to it, the card of the marker, the tiles, the search. A dialog
//! says so itself (`ui::Dialog`).
use super::{actions, state::Ui};
use crate::{core::Core, platform::back::closes};
use leptos::prelude::*;

/// So many taps have a step of their own in the history. A browser keeps about 50 steps, and there has to be room for what opens over the map.
const TAPS: usize = 30;

pub fn watch(core: Core, ui: Ui) {
    let one = |open: RwSignal<bool>| closes(Signal::derive(move || usize::from(open.get())), move || open.set(false));
    marking(core, ui);
    drawing(ui);
    closes(Signal::derive(move || usize::from(ui.listed())), move || ui.close_list());
    closes(Signal::derive(move || ui.place.with(|p| p.as_ref().map_or(0, |_| 1 + ui.trail.with(Vec::len)))), move || ui.back());
    closes(Signal::derive(move || usize::from(ui.choosing.get()) + usize::from(ui.at_second())), move || ui.back_in_card());
    one(ui.menu);
    one(ui.searching);
}

/// Marking: the unfolded bar, the taps of a Strecke that is not set yet, then done, as with "Fertig" (what is marked is marked).
fn marking(core: Core, ui: Ui) {
    let depth = move || if ui.working.with(Option::is_some) { 1 + ui.walk.with(Vec::len).min(TAPS) } else { 0 };
    closes(Signal::derive(depth), move || {
        if ui.walk.with_untracked(Vec::is_empty) {
            actions::stop_working(core, ui);
        } else {
            ui.walk.update(|taps| {
                let _ = taps.pop();
            });
        }
    });
    closes(Signal::derive(move || usize::from(ui.picker.with(Option::is_some))), move || ui.pick(None));
}

/// Drawing: the corners set, the latest first, then the drawing. The corners an outline came with are no steps, as long as they are there.
fn drawing(ui: Ui) {
    let came_with = Memo::new(move |before: Option<&Option<usize>>| {
        let now = ui.drawing.with(|d| d.as_ref().map(Vec::len))?;
        Some(before.copied().flatten().map_or(now, |n| n.min(now)))
    });
    let set = move || ui.drawing.with(|d| d.as_ref().map_or(0, Vec::len)) - came_with.get().unwrap_or(0);
    closes(Signal::derive(move || if came_with.get().is_some() { 1 + set().min(TAPS) } else { 0 }), move || {
        if untrack(set) > 0 {
            ui.drawing.update(|d| {
                let _ = d.as_mut().and_then(Vec::pop);
            });
        } else {
            ui.drawing.set(None);
        }
    });
}
