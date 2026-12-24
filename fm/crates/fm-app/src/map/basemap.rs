//! The street map under ours (OpenFreeMap), in the real Aktion. It is a guest: our own map stands first and works without it (no network, or
//! its server down); it is laid underneath when it comes, and asked for again until it does. Vector tiles from OpenStreetMap, no key, no
//! account; replaceable, only this file knows where it comes from.
use super::{bridge, view::with};
use crate::{app::state::Ui, core::net};
use leptos::prelude::*;
use std::time::Duration;

const LIGHT: &str = "https://tiles.openfreemap.org/styles/liberty";
const DARK: &str = "https://tiles.openfreemap.org/styles/dark";
/// Asked for again after this long, and twice as long after every failure, up to the second value.
const AGAIN: Duration = Duration::from_secs(4);
const AGAIN_MAX: Duration = Duration::from_secs(60);

/// Lay it under our map whenever our style was put on (`epoch`), in the colours of `dark`; shown or not as the person wants it (P1).
pub fn follow(ui: Ui, dark: Memo<bool>, epoch: RwSignal<u32>) {
    Effect::new(move |_| {
        let at = epoch.get();
        if at > 0 {
            fetch(ui, epoch, at, if dark.get_untracked() { DARK } else { LIGHT }, AGAIN);
        }
    });
    Effect::new(move |_| show(ui.basemap.get()));
}

fn show(on: bool) {
    with(|h| bridge::basemap(&h.map, on));
}

fn fetch(ui: Ui, epoch: RwSignal<u32>, at: u32, url: &'static str, again: Duration) {
    // the map was closed, or has another style by now (which fetches its own)
    let over = move || epoch.try_get_untracked() != Some(at);
    wasm_bindgen_futures::spawn_local(async move {
        let got = net::call("GET", url, None, false).await;
        if over() {
            return;
        }
        let style = got.ok().filter(|(status, _)| *status == 200).and_then(|(_, bytes)| String::from_utf8(bytes).ok());
        if style.and_then(|s| with(|h| bridge::add_basemap(&h.map, &s).is_ok())) == Some(true) {
            return show(ui.basemap.get_untracked());
        }
        set_timeout(
            move || {
                if !over() {
                    fetch(ui, epoch, at, url, (again * 2).min(AGAIN_MAX));
                }
            },
            again,
        );
    });
}
