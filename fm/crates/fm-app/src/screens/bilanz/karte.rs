//! The timeline of one Gebiet on a phone, under the map that shows every Lauf in the colour of its point. A tap leaves one Lauf alone on the map, a
//! second brings the others back.
use super::{
    hold,
    zeitleiste::{seen, Punkte, SharesNote},
};
use crate::{app::state::Ui, core::Core, model::lauffarben::Gefaerbt};
use fm_domain::{BlattId, LaufId};
use leptos::prelude::*;

#[component]
pub fn VerlaufKarte(core: Core, ui: Ui, blatt: BlattId) -> impl IntoView {
    hold(core, blatt.clone());
    let online = crate::platform::online_signal();
    let nur = RwSignal::new(None::<LaufId>);
    let info = Memo::new({
        let blatt = blatt.clone();
        move |_| seen(core, &blatt, online.get())
    });
    let punkte = Memo::new(move |_| info.with(|s| s.as_ref().map(|s| s.punkte.clone()).unwrap_or_default()));
    let shares = Memo::new(move |_| info.with(|s| s.as_ref().map(|s| s.shares)));
    Effect::new(move |_| ui.laeufe.set(Some(Gefaerbt { blatt: blatt.clone(), nur: nur.get() })));
    on_cleanup(move || ui.laeufe.set(None));
    let pick = move |lauf: LaufId| nur.update(|n| *n = if n.as_ref() == Some(&lauf) { None } else { Some(lauf) });
    view! {
        <div class="verlauf-karte farbig">
            {move || shares.get().map(|shares| view! { <SharesNote shares=shares /> })}
            <Punkte punkte=punkte nur=nur picks=true on_tap=pick />
        </div>
    }
}
