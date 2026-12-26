//! What the map shows. The street map belongs to a real Aktion: the try-out has its made-up streets.
use crate::{app::state::Ui, core::Core, text::t, ui::*};
use leptos::prelude::*;

#[component]
pub fn Karte(core: Core, ui: Ui) -> impl IntoView {
    let t = t();
    core.is_remote().then(|| {
        view! {
            <Block heading=t.einstellungen_karte()>
                <ul class="list">
                    <Switch label=t.einstellungen_strassenkarte() icon=IconName::Layers on=ui.basemap on_change=move |on: bool| {
                        ui.basemap.set(on);
                        crate::platform::set_basemap_wanted(on);
                    } />
                </ul>
            </Block>
        }
    })
}
