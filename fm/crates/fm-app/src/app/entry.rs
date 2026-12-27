//! What happens once when an Aktion is opened, and what has to outlive its screens: another language makes them anew (`lib.rs`), and the
//! person stays where they are.
use super::{
    actions,
    state::{Camera, Place, Ui},
};
use crate::core::{snack_of, Core, Heard};
use leptos::prelude::*;

/// Kept in [`Ui`], from the way into an Aktion until the way out of it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entry {
    /// The panel asked for by `?diag=1` has been opened.
    diagnosed: bool,
    /// All of the Aktion has been shown, and who was out with a Lauf is back in it.
    arrived: bool,
    /// The number of what was heard and said last.
    heard: Option<u64>,
    /// What the map showed when it was taken away: longitude, latitude, zoom, bearing.
    pub view: Option<[f64; 4]>,
}

/// For the frame of an Aktion, each time it is made.
pub fn watch(core: Core, ui: Ui) {
    // out of the Aktion, however it came to that (also a sign-in that ran out): the next one starts from the start
    on_cleanup(move || {
        if !core.running.get_untracked() {
            ui.entry.set_value(Entry::default());
        }
    });
    // with `?diag=1` the panel once at the start (as v5)
    let asked = web_sys::window().and_then(|w| w.location().search().ok()).is_some_and(|s| s.contains("diag=1"));
    if asked && !ui.entry.get_value().diagnosed {
        ui.entry.update_value(|e| e.diagnosed = true);
        ui.show(Place::Diagnose);
    }
    Effect::new(move |_| {
        let Some((number, heard)) = core.heard.get() else { return };
        if ui.entry.get_value().heard == Some(number) {
            return;
        }
        ui.entry.update_value(|e| e.heard = Some(number));
        // what went well is said quietly; a message is for what went wrong (FEATURES.md U9)
        match heard {
            Heard::Done(text) => ui.note(text),
            other => {
                if other == Heard::Update {
                    crate::platform::worker::look();
                }
                ui.snack.set(Some(snack_of(&other)))
            }
        }
    });
    // the first time the world is there: show all of it
    Effect::new(move |_| {
        if ui.entry.get_value().arrived {
            return;
        }
        let rings: Vec<[f64; 2]> =
            core.read(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
        let b = fm_field::geo::Bounds::of(&rings);
        if !b.is_empty() {
            ui.entry.update_value(|e| e.arrived = true);
            ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
            actions::back_out(core, ui);
        }
    });
}
