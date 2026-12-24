//! Reporting a fault or an idea, and reading what was reported (FEATURES.md P1). Reporting takes one sentence; the log goes along unless the person
//! leaves it out, and they can read before what goes. Who manages the Aktion has the list, reads and ticks off.
mod liste;
mod log;
mod melden;

pub use liste::{Meldung, MeldungLog, Meldungen};
pub use melden::{Melden, MeldenLog};

use crate::{
    core::{directory, Core},
    ui::*,
};
use leptos::prelude::*;

/// Can something be reported here? Only in an Aktion of a server: it goes to who manages that Aktion.
pub fn can_report(core: Core) -> bool {
    core.is_remote()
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

/// The actions of a page, at its lower right; the last one is what the page is for.
#[component]
fn Actions(children: Children) -> impl IntoView {
    view! { <div class="meldung-acts">{children()}</div> }
}

/// Nothing came: say it, and offer to ask again.
#[component]
fn Failed(#[prop(into)] again: Callback<()>) -> impl IntoView {
    view! {
        <Empty icon=IconName::CloudOff title=crate::text::t().meldung_laedt_nicht() text=crate::text::t().meldung_laedt_nicht_text()>
            <Button label=crate::text::t().meldung_nochmal() tone=Tone::Tonal icon=IconName::Repeat on_click=again />
        </Empty>
    }
}
