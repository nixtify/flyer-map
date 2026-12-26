//! The controls over the map: the rail at the side (zoom, where I am, north when turned). The bottom has the marker button (`marker.rs`)
//! or, while working or drawing, the bench (`bench/`).
use crate::{
    app::state::{Camera, Locate, Ui},
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// The buttons of the map, right under the search: closer, farther, where I am; the compass only while the map is turned (FEATURES.md N6).
/// Showing every Gebiet is a command of the search (t().karte_alle_gebiete()).
#[component]
pub fn Rail(core: crate::core::Core, ui: Ui) -> impl IntoView {
    view! {
        <div class="rail">
            <Toolbar kind=ToolbarKind::Upright label=t().karte_knoepfe()>
                // on a phone too: one hand holds the phone, the thumb zooms (owner, 2026-11-29)
                <IconButton icon=IconName::Plus label=t().karte_naeher() on_click=move |()| ui.camera.set(Some(Camera::ZoomIn)) />
                <IconButton icon=IconName::Minus label=t().karte_weiter_weg() on_click=move |()| ui.camera.set(Some(Camera::ZoomOut)) />
                <ToolbarSep />
                // every Gebiet in view (owner, 2026-11-29: the focus over all of them is wanted back on the map)
                <IconButton icon=IconName::Fit label=t().karte_alle_gebiete() on_click=move |()| crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::ShowAll) />
                <IconButton
                    icon=Signal::derive(move || if ui.locate.get() == Locate::Following { IconName::Located } else { IconName::Locate })
                    label=Signal::derive(move || {
                        match ui.locate.get() {
                            Locate::Off => t().karte_standort(),
                            Locate::Seeking => t().karte_standort_suche(),
                            Locate::Shown => t().karte_standort_hin(),
                            Locate::Following => t().karte_standort_aus(),
                        }
                    })
                    pressed=Signal::derive(move || matches!(ui.locate.get(), Locate::Following | Locate::Seeking))
                    on_click=move |()| crate::app::locate::tap(ui)
                />
                // the houses of all Gebiete, not only of the one worked in (owner, 2026-12-26)
                <IconButton
                    icon=IconName::Eye
                    label=Signal::derive(move || if ui.all_houses.get() { t().karte_haeuser_aus() } else { t().karte_haeuser_alle() })
                    pressed=ui.all_houses
                    on_click=move |()| {
                        let on = !ui.all_houses.get_untracked();
                        ui.all_houses.set(on);
                        crate::platform::set_all_houses_wanted(on);
                    }
                />
                <Show when=move || ui.rotated.get()>
                    <IconButton icon=IconName::Compass label=t().karte_norden() on_click=move |()| ui.camera.set(Some(Camera::North)) />
                </Show>
            </Toolbar>
        </div>
    }
}
