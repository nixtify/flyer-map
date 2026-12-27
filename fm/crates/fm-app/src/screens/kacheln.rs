//! The menu of a phone or tablet (FEATURES.md N1): one button at the bottom start, out of which the tiles grow. Which there are says
//! `model/kacheln.rs`. A tap on the map, Escape and the button fold them back.
use crate::{
    app::state::{Place, Ui},
    core::Core,
    model::kacheln::{kacheln, restzeit, Blick, Gezeigt, Ziel},
    platform::focus::held,
    text::t,
    ui::*,
};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;

/// The day of a moment (ms), counted from 1970, in the time zone of the device.
fn day(ms: u64) -> i64 {
    let zone = js_sys::Date::new(&(ms as f64).into()).get_timezone_offset() as i64;
    ((ms / 60_000) as i64 - zone).div_euclid(24 * 60)
}

fn go(core: Core, ui: Ui, ziel: &Ziel) {
    ui.menu.set(false);
    match ziel {
        Ziel::Liste(tab) => super::topbar::open_studio(core, ui, *tab),
        Ziel::Ort(place) => ui.enter(Place::clone(place)),
        Ziel::Idee => ui.enter(super::meldung::idea(core)),
    }
}

#[component]
pub fn Kacheln(core: Core, ui: Ui) -> impl IntoView {
    // worked out only while it is open; folding away it keeps what it showed
    let tiles = Memo::new(move |before: Option<&Vec<Gezeigt>>| {
        if !ui.menu.get() {
            return before.cloned().unwrap_or_default();
        }
        ui.second.track();
        let team = core.people(PeopleAsk::List).map_or(0, |p| p.people.len());
        let melden = super::meldung::can_report(core);
        core.read(|i| kacheln(&Blick { device: &i.device, team, melden, now: crate::core::now() })).unwrap_or_default()
    });
    let rest = Memo::new(move |_| {
        ui.menu.track();
        let window = core.read(|i| (i.device.world().rahmen.von, i.device.world().rahmen.bis));
        window.and_then(|(von, bis)| restzeit(day(crate::core::now()), von.map(day), bis.map(day)))
    });
    let value = move |name: String| Signal::derive(move || tiles.with(|all| all.iter().find(|k| k.name == name).and_then(|k| k.wert.clone())));
    // folded away while the keyboard is on a tile: it goes on at the button they came out of (and a page that opened comes back to it)
    let button = NodeRef::<leptos::html::Button>::new();
    Effect::new(move |was: Option<bool>| {
        let open = ui.menu.get();
        if was == Some(true) && !open && held().is_some_and(|el| el.closest(".menu-tiles").ok().flatten().is_some()) {
            if let Some(button) = button.get_untracked() {
                let _ = button.focus();
            }
        }
        open
    });
    let label = move || if ui.menu.get() { t().allgemein_schliessen() } else { t().navigation_menue() };
    view! {
        <nav class="menu-tiles" id="menu-tiles" class:open=move || ui.menu.get() aria-label=t().navigation_bereiche() inert=move || (!ui.menu.get()).then_some("")>
            {move || rest.get().map(|rest| view! { <p class="menu-rest">{rest}</p> })}
            <Tiles>
                <For each=move || tiles.get() key=|k| k.name.clone() let:k>
                    <Tile icon=k.icon label=k.name.clone() value=value(k.name) on_click=move |()| go(core, ui, &k.ziel) />
                </For>
            </Tiles>
        </nav>
        <button
            node_ref=button
            type="button"
            class="menu-btn state"
            aria-label=label
            title=label
            aria-controls="menu-tiles"
            aria-expanded=move || ui.menu.get().to_string()
            on:click=move |_| {
                ui.choosing.set(false);
                ui.searching.set(false);
                ui.menu.update(|open| *open = !*open);
            }
        >
            <Icon name=Signal::derive(move || if ui.menu.get() { IconName::Close } else { IconName::Grid }) />
        </button>
    }
}
