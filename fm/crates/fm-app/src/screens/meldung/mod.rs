//! Reporting a fault or an idea, and reading what was reported (FEATURES.md W10). Reporting takes one sentence; the log goes along only when the
//! person chooses it, and they can read before all that goes. Who manages the Aktion has the list, reads and ticks off.
mod bereich;
mod bild;
mod board;
mod eine;
mod entwurf;
mod liste;
mod log;
mod melden;

pub use bereich::MeldungenBereich;
pub use eine::{Meldung, MeldungLog};
pub use liste::Meldungen;
pub use melden::{about, fault, idea, unsent, Melden, MeldenBereich, MeldenLog};

use crate::{
    app::state::{Place, Ui},
    core::{directory, Core},
    text::t,
    ui::*,
};
use leptos::prelude::*;

const ASKED: &str = "melden";

/// Can something be reported here? Only in an Aktion of a server: it goes to who manages that Aktion.
pub fn can_report(core: Core) -> bool {
    core.is_remote()
}

/// One of the pages on which a Meldung is written.
pub fn is_reporting(place: &Option<Place>) -> bool {
    matches!(place, Some(Place::Melden | Place::MeldenBereich | Place::MeldenLog))
}

/// What can be done about an error message: reporting it, where that is possible and not being done already.
pub fn on_failed(core: Core, ui: Ui) -> OnFailed {
    OnFailed {
        label: Callback::new(|()| t().meldung_titel()),
        when: Signal::derive(move || can_report(core) && !ui.place.with(is_reporting)),
        run: Callback::new(move |said: String| about(core, ui, &said)),
    }
}

/// After a fault the app was loaded anew to report it (`crashed` in lib.rs asks for it in the address): once, then the address is as it was.
pub fn asked_for(core: Core, ui: Ui) {
    let address = window().location();
    let (Ok(search), Ok(path)) = (address.search(), address.pathname()) else { return };
    let Ok(asked) = web_sys::UrlSearchParams::new_with_str(&search) else { return };
    if asked.get(ASKED).is_none() {
        return;
    }
    asked.delete(ASKED);
    let rest = String::from(asked.to_string());
    let clean = if rest.is_empty() { path } else { format!("{path}?{rest}") };
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&clean));
    }
    if can_report(core) {
        ui.show(Place::Melden);
    }
}

/// The address that loads the app anew and opens the page for reporting.
pub fn address_to_report() -> String {
    let search = window().location().search().unwrap_or_default();
    format!("{search}{}{ASKED}=1", if search.is_empty() { "?" } else { "&" })
}

/// May this person read the Meldungen of the open Aktion? (A hint for what is offered; the server decides.)
pub fn may_read(core: Core) -> bool {
    core.peek_remote(|r| (r.org.clone(), r.aktion.clone()))
        .and_then(|(org, aktion)| core.peek(|i| directory::may_manage(&i.device.me().access, &org, Some(&aktion))))
        .unwrap_or(false)
}

fn offset() -> i64 {
    -(js_sys::Date::new_0().get_timezone_offset() as i64)
}

/// Nothing to show here: one sentence why, and maybe the way on.
#[component]
fn Blank(icon: IconName, #[prop(into)] text: String, #[prop(optional)] children: Option<Children>) -> impl IntoView {
    view! {
        <div class="empty">
            <span class="shape"><Icon name=icon /></span>
            <p class="body-l">{text}</p>
            {children.map(|c| c())}
        </div>
    }
}

/// Nothing came: say it, and offer to ask again.
#[component]
fn Failed(#[prop(into)] again: Callback<()>) -> impl IntoView {
    view! {
        <Blank icon=IconName::CloudOff text=t().meldung_laedt_nicht()>
            <Button label=t().meldung_nochmal() tone=Tone::Tonal icon=IconName::Repeat on_click=again />
        </Blank>
    }
}
