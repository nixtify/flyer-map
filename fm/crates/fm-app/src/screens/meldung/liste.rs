//! The Meldungen for who manages the Aktion: what is open first, then what is done. On a wide screen the list and the one chosen stand side by side.
use super::{
    board::{Board, Load},
    eine::{waiting, One},
    log::LogView,
    offset, Blank, Failed,
};
use crate::{
    app::state::{Form, Place, Ui},
    core::{
        meldung::{Art, Reported},
        now, Core,
    },
    model::{
        meldung::{headline, when, words},
        search::fits,
    },
    text::t,
    ui::*,
};
use leptos::{html::Div, prelude::*};
use wasm_bindgen::JsCast;

/// From so many on there is a search over the list (design manifest §2).
const SEARCH_FROM: usize = 8;

fn row(m: &Reported, chosen: Signal<Option<String>>, choose: Callback<String>) -> impl IntoView {
    let lead = match (m.done_at, m.art) {
        (Some(_), _) => Lead::Primary(IconName::Check),
        (None, Art::Fehler) => Lead::Icon(IconName::Warning),
        (None, Art::Idee) => Lead::Icon(IconName::Message),
    };
    let (id, own) = (m.id.clone(), m.id.clone());
    let selected = Signal::derive(move || chosen.with(|c| c.as_ref() == Some(&own)));
    view! {
        <Row
            headline=headline(&m.text)
            support=format!("{} · {}", when(m.written_at, now(), offset()), m.geraet.split(" · ").next().unwrap_or_default())
            lead=lead
            selected=selected
            on_click=move |()| choose.run(id.clone())
        >
            <Icon name=IconName::Chevron />
        </Row>
    }
}

/// What scrolls the list on a phone.
fn scroller(node: NodeRef<Div>) -> Option<web_sys::Element> {
    let el: web_sys::Element = node.get_untracked()?.unchecked_into();
    el.closest(".sheet-body").ok().flatten()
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
    let wide = Memo::new(move |_| ui.form.get() == Form::Desktop);
    let root = NodeRef::<Div>::new();
    // back from one of them: where the list was
    let was = board.with_value(|b| b.scrolled.take());
    request_animation_frame(move || {
        if let Some(el) = scroller(root) {
            el.set_scroll_top(was);
        }
    });
    let choose = Callback::new(move |id: String| {
        board.with_value(|b| b.ask(id.clone()));
        if !wide.get_untracked() {
            board.with_value(|b| b.scrolled.set(scroller(root).map_or(0, |el| el.scroll_top())));
            ui.show(Place::Meldung(id));
        }
    });
    let chosen = Signal::derive(move || open.with(|o| o.as_ref().filter(|_| wide.get()).map(|o| o.id.clone())));
    let part = move |done: bool| {
        let rows = list.with(|l| {
            let q = query.get();
            l.iter().filter(|m| m.done_at.is_some() == done && fits(&words(m), &q)).map(|m| row(m, chosen, choose)).collect::<Vec<_>>()
        });
        let heading = if done { t().meldung_erledigt() } else { t().meldung_offen() };
        (!rows.is_empty()).then(|| view! { <List heading=heading>{rows}</List> })
    };
    let found = move || list.with(|l| l.iter().any(|m| fits(&words(m), &query.get())));
    let look = move |()| board.with_value(Board::look);
    let older = Signal::derive(move || if query.with(|q| q.trim().is_empty()) { t().meldung_aeltere() } else { t().meldung_in_aelteren_suchen() });
    // each one, and its log, begins at its top
    let beside = Memo::new(move |_| open.with(|o| o.as_ref().filter(|_| wide.get()).map(|o| (o.id.clone(), o.log))));
    let log = move |on: bool| open.update(|o| o.iter_mut().for_each(|o| o.log = on));
    view! {
        <div class="meldungen" class:wide=wide node_ref=root>
            <div class="meldungen-list stack tight">
                <Show when=move || { list.with(Vec::len) >= SEARCH_FROM }>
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
                {move || part(false)}
                {move || part(true)}
                {move || match load.get() {
                    Load::Looking => waiting(),
                    Load::Failed => view! { <Failed again=look /> }.into_any(),
                    Load::Here if list.with(Vec::is_empty) => view! { <Blank icon=IconName::Mailbox text=t().meldung_keine() /> }.into_any(),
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
                                Some(Ok((_, log))) => log.clone().unwrap_or_default(),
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
