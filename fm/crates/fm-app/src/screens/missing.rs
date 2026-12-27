//! Under the search bar: the Gebiet worked in is not all here (its houses, or what is done in them), and when that comes. Without it an empty
//! map or houses that all look open would pass for the truth. The way on is another Gebiet.
use crate::{
    app::state::{StudioTab, Ui},
    core::{missing, Core},
    model::ausgang::Rest,
    text::t,
    ui::*,
};
use fm_domain::GebietId;
use leptos::prelude::*;

/// Loading takes a moment each time a Gebiet is opened; only what takes longer is worth a word.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(2);

#[component]
pub fn Missing(core: Core, ui: Ui) -> impl IntoView {
    let lacks = Memo::new(move |_| {
        let g = ui.working.get()?;
        core.missing(&g).map(|what| (g, what))
    });
    let waiting = Memo::new(move |_| lacks.with(|l| l.as_ref().map(|(g, _)| g.clone())));
    let late = RwSignal::new(None::<GebietId>);
    Effect::new(move |_| {
        late.set(None);
        let Some(g) = waiting.get() else { return };
        if let Ok(timer) = set_timeout_with_handle(move || late.set(Some(g)), PATIENCE) {
            on_cleanup(move || timer.clear());
        }
    });
    let said = Memo::new(move |_| {
        let live = ui.rest.get().is_some_and(Rest::is_open);
        let (g, what) = lacks.get().filter(|(g, _)| late.with(|l| l.as_ref() == Some(g)))?;
        core.read(|i| {
            Some(match what {
                missing::Missing::Houses => {
                    let name = i.device.world().gebiet(&g)?.name.clone();
                    (t().karte_fehlt(name), if live { t().karte_fehlt_laedt() } else { t().karte_fehlt_ohne_netz() })
                }
                missing::Missing::Marks => (t().karte_stand_unbekannt(), if live { t().karte_stand_laedt() } else { t().karte_stand_ohne_netz() }),
            })
        })
        .flatten()
    });
    move || {
        said.get().map(|(what, when)| {
            view! {
                <div class="map-job missing" role="status">
                    <Icon name=IconName::Warning />
                    <div class="map-job-text">
                        <span class="map-job-name">{what}</span>
                        <span class="map-job-step">{when}</span>
                    </div>
                    <IconButton icon=IconName::MapPin label=t().navigation_gebiete() on_click=move |()| super::topbar::open_studio(core, ui, StudioTab::Gebiete) />
                </div>
            }
        })
    }
}
