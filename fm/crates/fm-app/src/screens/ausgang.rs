//! In the search bar: how many edits of this device the server has not confirmed, and for a moment that it has them all (`model/ausgang.rs`). A
//! tap says it in words.
use crate::{
    app::state::Ui,
    core::Core,
    model::ausgang::{self, Rest, Sign, Way},
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// Looks at the device; to be called several times a second. The screens hear of it only when something changed.
pub fn watch(core: Core, ui: Ui) -> impl Fn() {
    let online = crate::platform::online_signal();
    let ausgang = StoredValue::new(ausgang::Ausgang::default());
    move || {
        // (the server of the try-out is on this device)
        let network = online.get_untracked() || !core.is_remote();
        let rest = core.peek(|i| Rest::of(&i.device, network));
        if ui.rest.get_untracked() != rest {
            ui.rest.set(rest);
        }
        let sign = ausgang.try_update_value(|a| a.look(rest, core.refused.get_value(), crate::core::now())).unwrap_or_default();
        if ui.outgoing.get_untracked() != sign {
            ui.outgoing.set(sign);
        }
    }
}

#[component]
pub fn Ausgang(ui: Ui) -> impl IntoView {
    let there = Memo::new(move |_| ui.outgoing.get() != Sign::Nothing);
    let arrived = Memo::new(move |_| ui.outgoing.get() == Sign::Arrived);
    let words = move |sign| match sign {
        Sign::Waiting(rest) => rest.words(),
        _ => t().verbindung_angekommen(),
    };
    let label = move || words(ui.outgoing.get());
    let count = move || match ui.outgoing.get() {
        Sign::Waiting(Rest { count, .. }) => Some(count),
        _ => None,
    };
    let icon = move || match ui.outgoing.get() {
        Sign::Waiting(Rest { way: Way::Open, .. }) => IconName::CloudUp,
        Sign::Waiting(_) => IconName::CloudOff,
        _ => IconName::CloudOk,
    };
    view! {
        <Show when=move || there.get()>
            <button type="button" class="outgoing state" class:arrived=move || arrived.get() aria-label=label title=label on:click=move |_| ui.tell(words(ui.outgoing.get_untracked()))>
                {move || view! { <Icon name=icon() /> }}
                {move || count().map(|n| view! { <span class="outgoing-count">{n}</span> })}
            </button>
        </Show>
    }
}
