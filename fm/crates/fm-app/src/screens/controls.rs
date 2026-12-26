//! The controls over the map: the rail at the side (zoom, all Gebiete, north when turned) and where I am, which on a phone stands in the corner
//! at the bottom (`marker/corner.rs`).
use crate::{
    app::{
        locate,
        state::{Camera, Form, Locate, Ui},
    },
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// The button for the own position, wherever it stands: what it shows and does.
#[derive(Clone, Copy)]
pub struct Here {
    ui: Ui,
    pub icon: Signal<IconName>,
    pub label: Signal<String>,
    pub on: Signal<bool>,
}

impl Here {
    pub fn new(ui: Ui) -> Here {
        Here {
            ui,
            icon: Signal::derive(move || if ui.locate.get() == Locate::Following { IconName::Located } else { IconName::Locate }),
            label: Signal::derive(move || match ui.locate.get() {
                Locate::Off => t().karte_standort(),
                Locate::Seeking => t().karte_standort_suche(),
                Locate::Shown => t().karte_standort_hin(),
                Locate::Following => t().karte_standort_aus(),
            }),
            on: Signal::derive(move || matches!(ui.locate.get(), Locate::Following | Locate::Seeking)),
        }
    }

    pub fn tap(self) {
        locate::tap(self.ui);
    }
}

/// The buttons of the map, right under the search: closer, farther, every Gebiet; the compass only while the map is turned (FEATURES.md N6).
#[component]
pub fn Rail(core: crate::core::Core, ui: Ui) -> impl IntoView {
    let here = Here::new(ui);
    // a phone has it in the corner at the bottom, unless the bench is there
    let with_here = move || ui.form.get() == Form::Desktop || ui.busy();
    view! {
        <div class="rail">
            <Toolbar kind=ToolbarKind::Upright label=t().karte_knoepfe()>
                // on a phone too: one hand holds the phone, the thumb zooms (owner, 2026-11-29)
                <IconButton icon=IconName::Plus label=t().karte_naeher() on_click=move |()| ui.camera.set(Some(Camera::ZoomIn)) />
                <IconButton icon=IconName::Minus label=t().karte_weiter_weg() on_click=move |()| ui.camera.set(Some(Camera::ZoomOut)) />
                <ToolbarSep />
                // every Gebiet in view (owner, 2026-11-29: the focus over all of them is wanted back on the map)
                <IconButton icon=IconName::Fit label=t().karte_alle_gebiete() on_click=move |()| crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::ShowAll) />
                <Show when=with_here>
                    <IconButton icon=here.icon label=here.label pressed=here.on on_click=move |()| here.tap() />
                </Show>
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
