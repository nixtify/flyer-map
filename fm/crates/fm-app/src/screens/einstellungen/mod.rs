//! The settings: what this device keeps for the person, part by part, each in its own file. Everything takes effect at once; what this device or
//! this Aktion does not have is not shown.
mod design;
mod geraet;
mod karte;
mod konto;
mod markieren;
mod sprache;
mod updates;

use crate::{app::state::Ui, core::Core};
use leptos::prelude::*;

#[component]
pub fn Settings(core: Core, ui: Ui) -> impl IntoView {
    view! {
        <div class="stack">
            <design::Design ui=ui />
            <markieren::Markieren ui=ui />
            <karte::Karte core=core ui=ui />
            <sprache::Sprache />
            <geraet::Geraet core=core ui=ui />
            <konto::Konto core=core ui=ui />
        </div>
    }
}
