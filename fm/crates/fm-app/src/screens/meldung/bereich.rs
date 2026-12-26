//! Where it hurts: chosen by who reports, and by who reads to see only these.
use super::board::Board;
use crate::{
    app::state::{Place, Ui},
    core::{
        meldung::{Bereich, Filter},
        Core,
    },
    model::meldung::bereich,
    text::t,
    ui::*,
};
use leptos::prelude::*;

pub fn sign(b: Bereich) -> IconName {
    match b {
        Bereich::Karte => IconName::House,
        Bereich::Markieren => IconName::Brush,
        Bereich::Lauf => IconName::Flag,
        Bereich::Abgleich => IconName::Sync,
        Bereich::Einladen => IconName::Link,
        Bereich::Anmelden => IconName::Lock,
        Bereich::Sonst => IconName::More,
    }
}

/// A row for each.
#[component]
pub fn Bereiche(#[prop(into)] chosen: Signal<Option<Bereich>>, #[prop(into)] choose: Callback<Bereich>) -> impl IntoView {
    Bereich::ALL
        .map(|b| {
            view! {
                <Row headline=bereich(b) lead=Lead::Icon(sign(b)) selected=Signal::derive(move || chosen.get() == Some(b)) on_click=move |()| choose.run(b)>
                    <Icon name=IconName::Chevron />
                </Row>
            }
        })
        .into_iter()
        .collect_view()
}

/// Of which the list shows the Meldungen.
#[component]
pub fn MeldungenBereich(core: Core, ui: Ui) -> impl IntoView {
    let board = StoredValue::new_local(Board::here(core, ui));
    let filter = RwSignal::from(board.with_value(|b| b.filter.clone()));
    let go = move |bereich: Option<Bereich>| {
        board.with_value(|b| b.only(Filter { bereich, ..filter.get_untracked() }));
        ui.show(Place::Meldungen);
    };
    view! {
        <ul class="list">
            <Row
                headline=t().meldung_alle_bereiche()
                lead=Lead::Icon(IconName::Layers)
                selected=Signal::derive(move || filter.with(|f| f.bereich.is_none()))
                on_click=move |()| go(None)
            >
                <Icon name=IconName::Chevron />
            </Row>
            <Bereiche chosen=Signal::derive(move || filter.with(|f| f.bereich)) choose=move |b| go(Some(b)) />
        </ul>
    }
}
