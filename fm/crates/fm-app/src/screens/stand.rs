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
        let percent = s.percent.map(|p| t().gebiete_prozent(p));
        let name = s.gebiet.as_ref().map(|g| g.1.clone());
        let place = name.clone().unwrap_or_else(|| t().navigation_gebiete());
        let label = percent.as_ref().map_or(place.clone(), |percent| format!("{place}, {percent}"));
        let open = move |_| match &s.gebiet {
            Some((g, _)) => ui.show(Place::Gebiet(g.clone())),
            None => super::topbar::open_studio(core, ui, StudioTab::Gebiete),
        };
        view! {
            <button type="button" class="stand state" aria-label=label.clone() title=label on:click=open>
                {name.map(|n| view! { <span class="stand-name">{n}</span> })}
                {percent.map(|p| view! { <span class="stand-percent">{p}</span> })}
            </button>
            {s.percent.map(|p| view! { <span class="stand-line" aria-hidden="true" style=format!("--value:{}", p.min(100))></span> })}
        }
    };
    move || now.get().map(view)
}
