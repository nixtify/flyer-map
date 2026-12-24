//! What the map feels like on a real device, for the report of the diagnostics: how long the frames take while it moves, how long a tap takes
//! until its colour stands on the screen, and how often the map was given new data (which has to stay still while nobody does anything).
use super::bridge;
use std::cell::Cell;
use wasm_bindgen::{prelude::*, JsCast};

/// A colour that comes later than this after a tap belongs to something else (somebody else's mark).
const TAP_MS: f64 = 5000.0;

thread_local! {
    static TAPPED: Cell<Option<f64>> = const { Cell::new(None) };
}

/// Tells the frame counter when the map moves: only those frames say how it feels.
pub fn follow(map: &bridge::MlMap) {
    for (event, on) in [("movestart", true), ("moveend", false)] {
        let heard = Closure::<dyn FnMut()>::new(move || crate::diag::sense::map_moves(on));
        bridge::on(map, event, heard.as_ref().unchecked_ref());
        heard.forget();
    }
}

/// The map understood a tap inside a Gebiet that is worked in.
pub fn tapped() {
    TAPPED.set(Some(crate::diag::now()));
}

/// Houses or streets were given another colour: `keys` of them.
pub fn painted(keys: usize) {
    if keys == 0 {
        return;
    }
    let Some(at) = TAPPED.take().filter(|at| crate::diag::now() - at < TAP_MS) else { return };
    // the next frame draws the colour, the one after it begins when that is done
    leptos::prelude::request_animation_frame(move || {
        leptos::prelude::request_animation_frame(move || fm_diag::observe("map.tap_ms", crate::diag::now() - at));
    });
}

/// New data for one source of the map.
pub fn feed(map: &bridge::MlMap, source: &str, json: &str) {
    fm_diag::count("map.fed", 1);
    bridge::set_data(map, source, json);
}
