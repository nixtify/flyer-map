//! Looking for a newer version by hand, and what came of it.
use crate::{
    app::update::{Found, Updates},
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// Look for a newer version now (it comes by itself too, `app/update.rs`). Not where the browser keeps no version on the device: there every
/// start is the newest.
#[component]
pub fn SearchUpdates() -> impl IntoView {
    let updates = use_context::<Updates>().filter(|_| crate::platform::worker::there());
    let looking = RwSignal::new(false);
    updates.map(|updates| {
        let look = move |()| {
            if looking.get_untracked() {
                return;
            }
            looking.set(true);
            leptos::task::spawn_local(async move {
                updates.look_now().await;
                // the settings may be closed by now
                let _ = looking.try_set(false);
            });
        };
        updates.found.set(None);
        let found = Signal::derive(move || {
            updates.found.get().map_or_else(String::new, |found| match found {
                Found::Newest => t().update_aktuell(),
                Found::Loading => t().update_laedt(),
                Found::There => t().update_da(),
                Found::Typing => t().update_wartet_text(),
                Found::Reporting => t().update_wartet_meldung(),
                Found::Full => t().update_wartet_platz(),
                Found::Broken => t().update_abgebrochen(),
                Found::NoAnswer => t().update_kein_netz(),
            })
        });
        view! {
            <Row headline=t().update_suchen() support=found lead=Lead::Icon(IconName::Download) on_click=look>
                {move || looking.get().then(|| view! { <Loading size=LoadingSize::Small /> })}
            </Row>
        }
    })
}
