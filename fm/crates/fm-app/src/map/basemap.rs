//! The street map under ours (OpenFreeMap), in the real Aktion. It is a guest: our own map stands first and works without it (no network, or
//! its server down); it is laid underneath when it comes, and asked for again until it does. Vector tiles from OpenStreetMap, no key, no
//! account; replaceable, only this file knows where it comes from.
use super::{bridge, view::with};
use crate::{app::state::Ui, core::net, platform};
use leptos::prelude::*;
use std::time::Duration;

const LIGHT: &str = "https://tiles.openfreemap.org/styles/liberty";
const DARK: &str = "https://tiles.openfreemap.org/styles/dark";
/// Given up after this long without an answer: a server that takes the request and never answers must not end the asking.
const WAIT_MS: u32 = 15_000;
/// Asked for again after this long, and twice as long after every failure, up to the second value.
const AGAIN: Duration = Duration::from_secs(4);
const AGAIN_MAX: Duration = Duration::from_secs(60);

/// What is being asked for: a later wish (another style, switched off, no network) makes the earlier one void.
#[derive(Clone, Copy)]
struct Wish {
    now: StoredValue<u32>,
    mine: u32,
}

impl Wish {
    fn next(now: StoredValue<u32>) -> Wish {
        now.update_value(|n| *n = n.wrapping_add(1));
        Wish { now, mine: now.get_value() }
    }

    /// No longer wanted, or the map was closed.
    fn over(self) -> bool {
        self.now.try_get_value() != Some(self.mine)
    }
}

/// Lay it under our map whenever our style was put on (`epoch`), in the colours of `dark`. Asked for only while the person wants to see it
/// (P1) and the device has a network.
pub fn follow(ui: Ui, dark: Memo<bool>, epoch: RwSignal<u32>) {
    let online = platform::online_signal();
    let (wishes, laid) = (StoredValue::new(0u32), StoredValue::new(0u32));
    Effect::new(move |_| {
        let (at, wanted) = (epoch.get(), ui.basemap.get());
        with(|h| bridge::basemap(&h.map, wanted));
        let reachable = online.get();
        if at == laid.get_value() {
            return;
        }
        let wish = Wish::next(wishes);
        if wanted && reachable {
            fetch(wish, if dark.get_untracked() { DARK } else { LIGHT }, AGAIN, move || laid.set_value(at));
        }
    });
}

fn fetch(wish: Wish, url: &'static str, again: Duration, done: impl FnOnce() + 'static) {
    wasm_bindgen_futures::spawn_local(async move {
        let started = crate::diag::now();
        let got = net::elsewhere(url, None, WAIT_MS).await;
        if wish.over() {
            return;
        }
        let style = got.ok().filter(|(status, _)| *status == 200).and_then(|(_, bytes)| String::from_utf8(bytes).ok());
        if style.and_then(|s| with(|h| bridge::add_basemap(&h.map, &s).is_ok())) == Some(true) {
            fm_diag::observe("map.basemap_ms", crate::diag::now() - started);
            return done();
        }
        fm_diag::count("map.basemap.failed", 1);
        set_timeout(
            move || {
                if !wish.over() {
                    fetch(wish, url, (again * 2).min(AGAIN_MAX), done);
                }
            },
            again,
        );
    });
}
