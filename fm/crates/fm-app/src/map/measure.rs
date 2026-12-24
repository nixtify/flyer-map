//! What the map feels like on a real device, for the report of the diagnostics: how long the frames take while it moves, how long a tap takes
//! until its colour stands on the screen, and how often the map was given new data (which has to stay still while nobody does anything).
use super::bridge;
use std::cell::Cell;
use wasm_bindgen::{prelude::*, JsCast};

thread_local! {
    /// When the map understood the last tap, and the tap whose mark waits for its colour.
    static TAPPED: Cell<Option<f64>> = const { Cell::new(None) };
    static MARKING: Cell<Option<f64>> = const { Cell::new(None) };
}

/// Tells the frame counter when the map moves: only those frames say how it feels.
pub fn follow(map: &bridge::MlMap) {
    for (event, on) in [("movestart", true), ("moveend", false)] {
        let heard = Closure::<dyn FnMut()>::new(move || crate::diag::sense::map_moves(on));
        bridge::on(map, event, heard.as_ref().unchecked_ref());
        heard.forget();
    }
}

/// The map understood a tap. What it does is decided later: most taps mark nothing.
pub fn tapped() {
    TAPPED.set(Some(crate::diag::now()));
    MARKING.set(None);
}

/// The tap marks something: the colours that come next are its answer.
pub fn tap_marks() {
    MARKING.set(TAPPED.take());
}

/// The mark was refused: no colour will come.
pub fn tap_refused() {
    MARKING.set(None);
}

/// Houses or streets were given another colour: `keys` of them.
pub fn painted(keys: usize) {
    if keys == 0 {
        return;
    }
    let Some(at) = MARKING.take() else { return };
    // the next frame draws the colour, the one after it begins when that is done
    leptos::prelude::request_animation_frame(move || {
        leptos::prelude::request_animation_frame(move || fm_diag::observe("map.tap_ms", crate::diag::now() - at));
    });
}

/// New data of the Aktion for one source of the map (not the made-up streets of the try-out, which follow every move).
pub fn feed(map: &bridge::MlMap, source: &str, json: &str) {
    fm_diag::count("map.fed", 1);
    bridge::set_data(map, source, json);
}
