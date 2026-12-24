//! How far it is, in the search bar of a phone at rest: the Gebiet that matters now with its percent, and a thin line along the lower edge of the
//! bar (`model/stand.rs` says which). A tap opens the Gebiet, or the list of them where it is about all.
use crate::{
    app::state::{Place, StudioTab, Ui},
    core::Core,
    model::stand::{self, stand},
    text::t,
};
use leptos::prelude::*;

#[component]
pub fn Stand(core: Core, ui: Ui) -> impl IntoView {
    let now = Memo::new(move |_| {
        let working = ui.working.get();
        core.read(|i| stand(&i.device, working.as_ref(), crate::core::now())).flatten()
    });
    let view = move |s: stand::Stand| {
        let percent = t().gebiete_prozent(s.percent);
        let name = s.gebiet.as_ref().map(|g| g.1.clone());
        let label = format!("{}, {percent}", name.clone().unwrap_or_else(|| t().navigation_gebiete()));
        let open = move |_| match &s.gebiet {
            Some((g, _)) => ui.show(Place::Gebiet(g.clone())),
            None => super::topbar::open_studio(ui, StudioTab::Gebiete),
        };
        view! {
            <button type="button" class="stand state" aria-label=label.clone() title=label on:click=open>
                {name.map(|n| view! { <span class="stand-name">{n}</span> })}
                <span class="stand-percent">{percent}</span>
            </button>
            <span class="stand-line" aria-hidden="true" style=format!("--value:{}", s.percent.min(100))></span>
        }
    };
    move || now.get().map(view)
}
