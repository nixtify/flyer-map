//! Where the map comes from, always readable at its lower edge: the licence of OpenStreetMap asks for its name on the map and a link to the
//! licence, the street map under ours for that of OpenMapTiles. Our own streets and houses come from OpenStreetMap too, so its name stays
//! when the street map is switched off. The try-out draws a made-up place and names nobody. Another source belongs in this line.
use crate::{app::state::Ui, core::Core, text::t};
use leptos::prelude::*;

const STREET_MAP: [(&str, &str); 2] = [("OpenFreeMap", "https://openfreemap.org"), ("© OpenMapTiles", "https://www.openmaptiles.org/")];
const DATA: (&str, &str) = ("© OpenStreetMap", "https://www.openstreetmap.org/copyright");

#[component]
pub fn Credit(core: Core, ui: Ui) -> impl IntoView {
    let named = move || if ui.basemap.get() { STREET_MAP.to_vec() } else { Vec::new() }.into_iter().chain([DATA]);
    let link = |(name, url): (&'static str, &'static str)| view! { <a href=url target="_blank" rel="noopener noreferrer">{name}</a> };
    core.is_remote().then(|| {
        view! {
            <div class="credit" role="group" aria-label=t().karte_quellen()>
                {move || named().map(link).collect_view()}
            </div>
        }
    })
}
