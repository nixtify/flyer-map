//! The card over the buttons: which Gebiet, then with which Lauf. It grows out of them and folds back into them.
use super::{spots::spots, start, Choosing, Spot};
use crate::{
    app::{actions, state::Aim},
    model::search::{self, Cmd},
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// More Gebiete than this: the card has a field to find one.
const FIELD_FROM: usize = 6;

#[component]
pub(super) fn Card(choosing: Choosing) -> impl IntoView {
    let Choosing { core, ui, picked, .. } = choosing;
    let aim = ui.aim;
    // the card keeps its lines until it has folded away into the button (else it shrinks empty: a line at the bottom); then they go
    let filled = RwSignal::new(false);
    Effect::new(move |_| {
        if ui.choosing.get() {
            filled.set(true);
        } else {
            set_timeout(
                move || {
                    if ui.choosing.try_get_untracked() == Some(false) {
                        filled.try_set(false);
                    }
                },
                std::time::Duration::from_millis(450),
            );
        }
    });
    let all = Memo::new(move |_| {
        let mut all = if filled.get() { spots(core) } else { Vec::new() };
        all.retain(|s| aim.get() == Aim::Mark || s.startable());
        all
    });
    let spot = Memo::new(move |before: Option<&Option<Spot>>| {
        let picked = picked.get();
        // (what was picked is forgotten as the card closes: folding away it shows what it showed)
        if !ui.choosing.get() {
            return before.cloned().flatten();
        }
        picked.and_then(|g| all.with(|a| a.iter().find(|s| s.id == g).cloned()))
    });
    let heading = move || if aim.get() == Aim::Start { t().marker_lauf_starten() } else { t().marker_markieren() };
    view! {
        <div class="marker-card" role="dialog" aria-label=heading inert=move || (!ui.choosing.get()).then_some("")>
            {move || filled.get().then(|| match spot.get() {
                None => view! { <Where choosing=choosing all=all /> }.into_any(),
                Some(s) => view! { <How choosing=choosing all=all spot=s /> }.into_any(),
            })}
        </div>
    }
}

/// Which Gebiet. Drawing a new one is the last line for those who may.
#[component]
fn Where(choosing: Choosing, all: Memo<Vec<Spot>>) -> impl IntoView {
    let Choosing { core, ui, find, may_draw, .. } = choosing;
    let aim = ui.aim;
    let shown = Memo::new(move |_| {
        let q = find.get();
        all.with(|a| a.iter().filter(|s| search::fits(&s.name, &q)).cloned().collect::<Vec<_>>())
    });
    view! {
        <header class="marker-head">
            <span class="title-s grow">{if aim.get_untracked() == Aim::Start { t().marker_lauf_starten() } else { t().marker_markieren() }}</span>
        </header>
        <Show when=move || all.with(|a| a.len() > FIELD_FROM)>
            <div class="searchbar small marker-find">
                <Icon name=IconName::Search />
                <input
                    type="search"
                    placeholder=t().marker_gebiet_suchen()
                    aria-label=t().marker_gebiet_suchen()
                    prop:value=move || find.get()
                    on:input=move |e| find.set(event_target_value(&e))
                />
            </div>
        </Show>
        <ul class="list marker-list">
            <For each=move || shown.get() key=|s| s.clone() let:s>
                {
                    let s2 = s.clone();
                    let take = move |()| choosing.take(&s2);
                    // how far it is says the ring; a second line only where a Lauf is under way
                    match &s.run {
                        Some(r) => view! {
                            <Row headline=s.name.clone() support=t().marker_lauf_seit(&r.since, r.out as u32) lead=Lead::Primary(IconName::Flag) on_click=take>
                                <Ring value=s.percent meter=Meter::Done />
                            </Row>
                        }.into_any(),
                        None => view! {
                            <Row headline=s.name.clone() lead=Lead::Icon(IconName::MapPin) on_click=take>
                                <Ring value=s.percent meter=Meter::Done />
                            </Row>
                        }.into_any(),
                    }
                }
            </For>
            <Show when=move || may_draw.get() && aim.get() == Aim::Mark>
                <Row headline=t().suche_neues_gebiet() lead=Lead::Icon(IconName::Pen) on_click=move |()| crate::screens::topbar::run_cmd(core, ui, Cmd::NewGebiet) />
            </Show>
        </ul>
    }
}

/// With the Lauf under way, on with the one of today, a new one, or none.
#[component]
fn How(choosing: Choosing, all: Memo<Vec<Spot>>, spot: Spot) -> impl IntoView {
    let Choosing { core, ui, picked, may_draw, .. } = choosing;
    let several = move || all.with(|a| a.len() > 1) || may_draw.get();
    let startable = spot.startable();
    let g = StoredValue::new(spot.id);
    let out = move |lauf| actions::go_out(core, ui, &g.get_value(), lauf);
    view! {
        <header class="marker-head">
            <Show when=several>
                <IconButton icon=IconName::Back label=t().marker_anderes_gebiet() on_click=move |()| picked.set(None) />
            </Show>
            <span class="title-s grow">{spot.name}</span>
        </header>
        <ul class="list marker-list">
            {spot.run.filter(|r| r.may_join).map(|r| view! {
                <Row
                    headline=t().marker_mitmachen()
                    support=t().marker_lauf_seit(&r.since, r.out as u32)
                    lead=Lead::Primary(IconName::Flag)
                    on_click=move |()| out(Some(r.id.clone()))
                />
            })}
            {spot.resume.map(|(id, since)| view! {
                <Row
                    headline=t().marker_weitermachen()
                    support=t().marker_lauf_von(since)
                    lead=Lead::Primary(IconName::Repeat)
                    on_click=move |()| {
                        if crate::screens::gebiet::act_ok(core, ui, fm_domain::Body::RunResume { id: id.clone(), at: None }) {
                            out(Some(id.clone()));
                        }
                    }
                />
            })}
            {startable.then(|| view! {
                <Row headline=t().marker_lauf_starten() lead=Lead::Primary(IconName::Flag) on_click=move |()| start(ui, &g.get_value()) />
            })}
            <Row headline=t().marker_ohne_lauf() lead=Lead::Icon(IconName::Tap) on_click=move |()| out(None) />
        </ul>
    }
}
