//! The corner of the map on a phone: where I am, start a Lauf or the clock of the own one, and mark, the main one. In the look of [`Acts`];
//! its buttons live (the clock counts, the position is followed), so they are drawn here.
use super::Choosing;
use crate::{
    app::state::{Aim, Place},
    screens::{controls::Here, live},
    text::t,
    ui::*,
};
use leptos::prelude::*;

#[component]
pub(super) fn Corner(choosing: Choosing) -> impl IntoView {
    let Choosing { core, ui, any, may_draw, may_start, .. } = choosing;
    let here = Here::new(ui);
    let own = live::own(core);
    let clock = live::clock(core, ui);
    let asks = move |aim| Signal::derive(move || choosing.asks(aim));
    let (marks, starts) = (asks(Aim::Mark), asks(Aim::Start));
    view! {
        <Show when=move || !ui.menu.get()>
            <div class="acts" role="group" aria-label=t().allgemein_aktionen()>
                <button type="button" class="act state" aria-label=here.label title=here.label aria-pressed=move || here.on.get().to_string() on:click=move |_| here.tap()>
                    <Icon name=here.icon />
                </button>
                {move || match own.get() {
                    Some(run) => {
                        let label = if run.paused { t().laeufe_eigener_pause() } else { t().laeufe_eigener() };
                        view! {
                            <button type="button" class="act state clock" class:paused=run.paused aria-label=label.clone() title=label on:click=move |_| ui.show(Place::Lauf(run.id.clone()))>
                                <Icon name=IconName::Later />
                                <span class="tabular">{clock}</span>
                            </button>
                        }
                        .into_any()
                    }
                    None => view! {
                        <Show when=move || may_start.get()>
                            <button
                                type="button"
                                class="act state"
                                aria-label=t().marker_lauf_starten()
                                title=t().marker_lauf_starten()
                                aria-expanded=move || starts.get().to_string()
                                on:click=move |_| choosing.press(Aim::Start)
                            >
                                <Icon name=Signal::derive(move || if starts.get() { IconName::Close } else { IconName::Flag }) />
                            </button>
                        </Show>
                    }
                    .into_any(),
                }}
                <Show when=move || any.get() || may_draw.get()>
                    <button
                        type="button"
                        class="act state main"
                        aria-label=t().marker_markieren()
                        title=t().marker_markieren()
                        aria-haspopup="dialog"
                        aria-expanded=move || marks.get().to_string()
                        on:click=move |_| choosing.press(Aim::Mark)
                    >
                        <Icon name=Signal::derive(move || if marks.get() { IconName::Close } else { IconName::Brush }) />
                    </button>
                </Show>
            </div>
        </Show>
    }
}
