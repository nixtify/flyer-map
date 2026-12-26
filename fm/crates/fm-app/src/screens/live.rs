//! The Läufe under way. A phone shows the clock of the one the person is in, in the corner of the map and on the tile of the Läufe; a desktop has
//! room for a strip of chips, one for each.
use crate::{
    app::{
        actions,
        state::{Form, Place, Ui},
    },
    core::Core,
    model::{overview, uhr},
    text::t,
};
use fm_domain::{GebietId, LaufId};
use leptos::prelude::*;

/// A Lauf under way: its Gebiet, the Gebiet's name, how many are out (seen online, at least as many as have marked).
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub gebiet: GebietId,
    pub name: String,
    pub out: usize,
}

pub fn runs(core: Core) -> Memo<Vec<Run>> {
    Memo::new(move |_| {
        core.read(|i| {
            let world = i.device.world();
            overview::running(world)
                .into_iter()
                .filter_map(|l| {
                    let g = world.gebiet(&l.blatt.gebiet)?;
                    let here = i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(&l.id)).count();
                    Some(Run { gebiet: l.blatt.gebiet.clone(), name: g.name.clone(), out: here.max(usize::from(l.persons)) })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
    })
}

/// The Lauf the person is in ([`uhr::own`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub id: LaufId,
    pub paused: bool,
}

pub fn own(core: Core) -> Memo<Option<Own>> {
    Memo::new(move |_| core.read(|i| uhr::own(&i.device).map(|l| Own { id: l.id.clone(), paused: l.is_paused() })).flatten())
}

/// Its clock, second by second.
pub fn clock(core: Core, ui: Ui) -> Memo<String> {
    Memo::new(move |_| {
        ui.second.track();
        core.read(|i| uhr::own(&i.device).map(|l| uhr::reading(&i.device, l, crate::core::now()))).flatten().unwrap_or_default()
    })
}

/// One chip per Lauf under way, under the search of a desktop. A tap shows its Gebiet.
#[component]
pub fn LiveStrip(core: Core, ui: Ui, runs: Memo<Vec<Run>>) -> impl IntoView {
    let may_see = move || !runs.with(Vec::is_empty) && !ui.searching.get() && ui.form.get() == Form::Desktop;
    view! {
        <Show when=may_see>
            <div class="live" role="list" aria-label=t().laeufe_gerade()>
                <For each=move || runs.get() key=|r| r.gebiet.clone() let:run>
                    {
                        let g = run.gebiet.clone();
                        view! {
                            <button
                                type="button"
                                role="listitem"
                                class="live-chip state"
                                on:click=move |_| {
                                    actions::show_gebiet(core, ui, &g);
                                    ui.enter(Place::Gebiet(g.clone()));
                                }
                            >
                                <span class="live-dot" aria-hidden="true"></span>
                                <span class="live-name">{run.name.clone()}</span>
                                <span class="live-meta">{t().laeufe_unterwegs(run.out as u32)}</span>
                            </button>
                        }
                    }
                </For>
            </div>
        </Show>
    }
}
