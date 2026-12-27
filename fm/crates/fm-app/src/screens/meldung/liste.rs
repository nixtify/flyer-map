//! The Meldungen for who manages the Aktion: the serious ones first, then what else is open, then what is done. On a wide screen the list and the one chosen stand side by side.
use super::{
    board::{Board, Load},
    eine::{waiting, One},
    log::LogView,
    offset, Blank, Failed,
};
use crate::{
    app::state::{Form, Place, Ui},
    core::{
        meldung::{Art, Filter, Reported},
        now, Core,
    },
    model::{
        meldung::{bereich, title, when, words},
        search::fits,
    },
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// From so many on there is a search over the list (design manifest §2).
const SEARCH_FROM: usize = 8;

fn row(m: &Reported, chosen: Signal<Option<String>>, choose: Callback<String>) -> impl IntoView {
    let lead = match (m.done_at, m.art) {
        (Some(_), _) => Lead::Primary(IconName::Check),
        (None, Art::Fehler) => Lead::Icon(IconName::Warning),
        (None, Art::Idee) => Lead::Icon(IconName::Message),
    };
    let (id, own) = (m.id.clone(), m.id.clone());
    // (without words the headline says where already)
    let place = m.bereich.filter(|_| !m.text.trim().is_empty()).map(bereich);
    let device = m.geraet.split(" · ").next().unwrap_or_default().to_string();
    let support = place.into_iter().chain([when(m.written_at, now(), offset()), device]).collect::<Vec<_>>().join(" · ");
    let selected = Signal::derive(move || chosen.with(|c| c.as_ref() == Some(&own)));
    view! {
        <Row
            headline=title(m)
            support=support
            lead=lead
            selected=selected
            on_click=move |()| choose.run(id.clone())
        >
            <Icon name=IconName::Chevron />
        </Row>
    }
}

/// The parts of the list, in their order.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Schwer,
    Offen,
    Erledigt,
}

fn part_of(m: &Reported) -> Part {
    match (m.done_at, m.schwer) {
        (Some(_), _) => Part::Erledigt,
        (None, true) => Part::Schwer,
        (None, false) => Part::Offen,
    }
}

/// Of which kind, and of which Bereich, the list is.
#[component]
fn Filters(ui: Ui, #[prop(into)] filter: Signal<Filter>, #[prop(into)] only: Callback<Filter>) -> impl IntoView {
    let art = Memo::new(move |_| filter.with(|f| f.art));
    // (an idea hurts nowhere)
    let change = move |art: Option<Art>| only.run(Filter { art, bereich: filter.get_untracked().bereich.filter(|_| art != Some(Art::Idee)) });
    view! {
        <Choice
            label=t().meldung_art()
            options=vec![(None, t().meldung_alle(), None), (Some(Art::Fehler), t().meldung_fehler(), None), (Some(Art::Idee), t().meldung_ideen(), None)]
            tonal=true
            value=art
            on_change=change
        />
        <Show when=move || art.get() != Some(Art::Idee)>
            <ul class="list">
                <Row
                    headline=t().meldung_bereich()
                    support=Signal::derive(move || filter.with(|f| f.bereich).map_or_else(|| t().meldung_alle_bereiche(), bereich))
                    lead=Lead::Icon(IconName::Layers)
                    on_click=move |()| ui.show(Place::MeldungenBereich)
                >
                    <Icon name=IconName::Chevron />
                </Row>
            </ul>
        </Show>
    }
}

#[component]
pub fn Meldungen(core: Core, ui: Ui) -> impl IntoView {
    let board = StoredValue::new_local(Board::here(core, ui));
    let (list, next, load, query, open) = board.with_value(|b| {
        (
            RwSignal::from(b.list.clone()),
            RwSignal::from(b.next.clone()),
            RwSignal::from(b.load.clone()),
            RwSignal::from(b.query.clone()),
            RwSignal::from(b.open.clone()),
        )
    });
    let (filter, any) = board.with_value(|b| (RwSignal::from(b.filter.clone()), RwSignal::from(b.any.clone())));
    let only = move |f| board.with_value(|b| b.only(f));
    let wide = Memo::new(move |_| ui.form.get() == Form::Desktop);
    let choose = Callback::new(move |id: String| {
        board.with_value(|b| b.ask(id.clone()));
        if !wide.get_untracked() {
            ui.show(Place::Meldung(id));
        }
    });
    let chosen = Signal::derive(move || open.with(|o| o.as_ref().filter(|_| wide.get()).map(|o| o.id.clone())));
    // (a filter can leave fewer: what was searched is still there to be seen and cleared)
    let searching = Memo::new(move |_| list.with(Vec::len) >= SEARCH_FROM || query.with(|q| !q.is_empty()));
    let part = move |which: Part| {
        let rows = list.with(|l| {
            let q = query.get();
            l.iter().filter(|m| part_of(m) == which && fits(&words(m), &q)).map(|m| row(m, chosen, choose)).collect::<Vec<_>>()
        });
        let heading = match which {
            Part::Schwer => t().meldung_schwer(),
            Part::Offen => t().meldung_offen(),
            Part::Erledigt => t().meldung_erledigt(),
        };
        (!rows.is_empty()).then(|| view! { <List heading=heading>{rows}</List> })
    };
    let found = move || list.with(|l| l.iter().any(|m| fits(&words(m), &query.get())));
    let look = move |()| board.with_value(Board::look);
    let older = Signal::derive(move || if query.with(|q| q.trim().is_empty()) { t().meldung_aeltere() } else { t().meldung_in_aelteren_suchen() });
    // each one, and its log, begins at its top
    let beside = Memo::new(move |_| open.with(|o| o.as_ref().filter(|_| wide.get()).map(|o| (o.id.clone(), o.log))));
    let log = move |on: bool| open.update(|o| o.iter_mut().for_each(|o| o.log = on));
    view! {
        <div class="meldungen" class:wide=wide>
            <div class="meldungen-list stack tight">
                <Show when=move || { searching.get() }>
                    <div class="searchbar small">
                        <Icon name=IconName::Search />
                        <input
                            type="search"
                            placeholder=t().meldung_suchen()
                            aria-label=t().meldung_suchen()
                            prop:value=move || query.get()
                            on:input=move |e| query.set(event_target_value(&e))
                        />
                    </div>
                </Show>
                <Show when=move || any.get()>
                    <Filters ui=ui filter=filter only=only />
                </Show>
                {[Part::Schwer, Part::Offen, Part::Erledigt].map(|p| move || part(p)).into_iter().collect_view()}
                {move || match load.get() {
                    Load::Looking => waiting(),
                    Load::Failed => view! { <Failed again=look /> }.into_any(),
                    Load::Here if list.with(Vec::is_empty) && !any.get() => view! { <Blank icon=IconName::Mailbox text=t().meldung_keine() /> }.into_any(),
                    Load::Here => {
                        view! {
                            <Show when=move || !found()>
                                <p class="body muted">{t().allgemein_nichts_gefunden()}</p>
                            </Show>
                            <Show when=move || next.with(Option::is_some)>
                                <Button label=older tone=Tone::Tonal on_click=look />
                            </Show>
                        }
                            .into_any()
                    }
                }}
            </div>
            {move || {
                beside
                    .get()
                    .map(|(_, is_log)| {
                        let one = board.with_value(Clone::clone);
                        let what = if is_log {
                            let text = open.with_untracked(|o| match o.as_ref().and_then(|o| o.got.as_ref()) {
                                Some(Ok(whole)) => whole.log.clone().unwrap_or_default(),
                                _ => String::new(),
                            });
                            view! {
                                <header class="meldungen-head">
                                    <IconButton icon=IconName::Back label=t().meldung_zurueck_zur_meldung() on_click=move |()| log(false) />
                                    <h3 class="title-l">{t().meldung_technische_logs()}</h3>
                                </header>
                                <LogView text=text />
                            }
                                .into_any()
                        } else {
                            view! { <One board=one ui=ui on_log=move |()| log(true) on_list=move |()| open.set(None) /> }.into_any()
                        };
                        view! { <div class="meldungen-one">{what}</div> }
                    })
            }}
        </div>
    }
}
