//! The Meldungen for who manages the Aktion: what is open first, then what is done; one opened with its text, the device and the log. On a wide
//! screen the list and the one chosen stand side by side.
use super::{log::LogView, offset, Actions, Failed};
use crate::{
    app::state::{Form, Place, Ui},
    core::{
        meldung::{self, Art, Not, Reported},
        now, Core,
    },
    model::{
        meldung::{headline, history, version, when, words},
        overview::clock,
        search::fits,
    },
    text::t,
    ui::*,
};
use fm_diag::sent::Sent;
use leptos::{either::Either, prelude::*, task::spawn_local};

/// From so many on there is a search over the list (design manifest §2).
const SEARCH_FROM: usize = 8;
/// So many of the problems a log names stand on the page itself.
const NOTICED: usize = 3;

fn loading() -> AnyView {
    view! { <div class="row"><Loading size=LoadingSize::Small /><span class="body muted">{t().allgemein_laedt()}</span></div> }.into_any()
}

#[derive(Clone, Copy, PartialEq)]
enum Load {
    Looking,
    Here,
    Failed,
}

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

#[component]
pub fn Meldungen(core: Core, ui: Ui) -> impl IntoView {
    let list = RwSignal::new(Vec::<Reported>::new());
    let next = RwSignal::new(None::<String>);
    let load = RwSignal::new(Load::Looking);
    let query = RwSignal::new(String::new());
    // on a wide screen: the one beside the list
    let beside = RwSignal::new(None::<String>);
    let wide = Memo::new(move |_| ui.form.get() == Form::Desktop);
    let look = move |before: Option<String>| {
        let Some(aktion) = core.peek_remote(|r| r.aktion.clone()) else { return };
        load.set(Load::Looking);
        spawn_local(async move {
            let found = meldung::page(&aktion, before.as_deref()).await;
            match found {
                Ok((more, then)) => {
                    list.try_update(|l| {
                        if before.is_none() {
                            l.clear();
                        }
                        l.extend(more);
                    });
                    next.try_set(then);
                    load.try_set(Load::Here);
                }
                Err(_) => {
                    load.try_set(Load::Failed);
                }
            }
        });
    };
    look(None);
    let choose = Callback::new(move |id: String| {
        if ui.form.get_untracked() == Form::Desktop {
            beside.set(Some(id));
        } else {
            ui.show(Place::Meldung(id));
        }
    });
    let part = move |done: bool| {
        let rows = list.with(|l| {
            let q = query.get();
            l.iter().filter(|m| m.done_at.is_some() == done && fits(&words(m), &q)).map(|m| row(m, beside.into(), choose)).collect::<Vec<_>>()
        });
        let heading = if done { t().meldung_erledigt() } else { t().meldung_offen() };
        (!rows.is_empty()).then(|| view! { <List heading=heading>{rows}</List> })
    };
    let changed = Callback::new(move |m: Reported| list.update(|l| l.iter_mut().filter(|x| x.id == m.id).for_each(|x| *x = m.clone())));
    let found = move || list.with(|l| l.iter().any(|m| fits(&words(m), &query.get())));
    view! {
        <div class="meldungen" class:wide=wide>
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
                    Load::Looking => loading(),
                    Load::Failed => {
                        view! { <Failed again=move |()| look(next.get_untracked().filter(|_| list.with_untracked(|l| !l.is_empty()))) /> }.into_any()
                    }
                    Load::Here if list.with(Vec::is_empty) => {
                        view! { <Empty icon=IconName::Mailbox title=t().meldung_keine() text=t().meldung_keine_text() /> }.into_any()
                    }
                    Load::Here => {
                        view! {
                            <Show when=move || !found()>
                                <p class="body muted">{t().allgemein_nichts_gefunden()}</p>
                            </Show>
                            <Show when=move || next.with(Option::is_some)>
                                <Button label=t().meldung_aeltere() tone=Tone::Tonal on_click=move |()| look(next.get_untracked()) />
                            </Show>
                        }
                            .into_any()
                    }
                }}
            </div>
            {move || {
                wide.get()
                    .then(|| beside.get())
                    .flatten()
                    .map(|id| {
                        let log = RwSignal::new(None::<String>);
                        view! {
                            <div class="meldungen-one">
                                {move || match log.get() {
                                    None => Either::Left(view! { <One ui=ui id=id.clone() on_log=move |text| log.set(Some(text)) on_change=changed /> }),
                                    Some(text) => {
                                        Either::Right(
                                            view! {
                                                <IconButton icon=IconName::Back label=t().meldung_zurueck_zur_meldung() on_click=move |()| log.set(None) />
                                                <LogView text=text />
                                            },
                                        )
                                    }
                                }}
                            </div>
                        }
                    })
            }}
        </div>
    }
}

/// One Meldung, on a page of its own.
#[component]
pub fn Meldung(ui: Ui, id: String) -> impl IntoView {
    let place = Place::MeldungLog(id.clone());
    view! { <One ui=ui id=id on_log=move |_| ui.show(place.clone()) on_change=|_| () /> }
}

/// What came of asking for one.
type Asked = Option<Result<(Reported, Option<String>), Not>>;

fn ask(id: String) -> (RwSignal<Asked>, Callback<()>) {
    let got = RwSignal::new(None);
    let look = Callback::new(move |()| {
        let id = id.clone();
        got.set(None);
        spawn_local(async move {
            let answer = meldung::one(&id).await;
            got.try_set(Some(answer));
        });
    });
    look.run(());
    (got, look)
}

fn missing(why: Not, again: Callback<()>) -> AnyView {
    match why {
        Not::There => view! { <Empty icon=IconName::Mailbox title=t().meldung_weg() text=t().meldung_weg_text() /> }.into_any(),
        Not::Reached => view! { <Failed again=again /> }.into_any(),
    }
}

/// The log of one, on a page of its own.
#[component]
pub fn MeldungLog(id: String) -> impl IntoView {
    let (got, look) = ask(id);
    move || match got.get() {
        None => loading(),
        Some(Err(why)) => missing(why, look),
        Some(Ok((_, log))) => view! { <LogView text=log.unwrap_or_default() /> }.into_any(),
    }
}

/// The text, the device, what the log noticed, and ticking it off.
#[component]
fn One(ui: Ui, id: String, #[prop(into)] on_log: Callback<String>, #[prop(into)] on_change: Callback<Reported>) -> impl IntoView {
    let (got, look) = ask(id);
    move || match got.get() {
        None => loading(),
        Some(Err(why)) => missing(why, look),
        Some(Ok((m, log))) => {
            let set = move |m: Reported| {
                on_change.run(m.clone());
                got.update(|g| {
                    if let Some(Ok((there, _))) = g {
                        *there = m;
                    }
                });
            };
            shown(ui, &m, log, on_log, Callback::new(set)).into_any()
        }
    }
}

fn shown(ui: Ui, m: &Reported, log: Option<String>, on_log: Callback<String>, set: Callback<Reported>) -> impl IntoView {
    let (now, offset) = (now(), offset());
    let sent = log.as_deref().and_then(|l| serde_json::from_str::<Sent>(l).ok());
    let noticed = sent.iter().flat_map(|s| s.report.problems.iter().take(NOTICED)).map(|p| {
        let often = t().meldung_mal(p.count, clock(p.last_t, offset));
        view! { <Row headline=p.last_message.clone() support=often lead=Lead::Icon(crate::screens::diag::level_icon(p.level)) /> }
    });
    let noticed: Vec<_> = noticed.collect();
    let lines = sent.as_ref().map(|s| history(s).len());
    // without the network it waited on the device: then the two times differ by more than the way takes
    let written = (m.at.saturating_sub(m.written_at) > 60_000).then(|| t().meldung_geschrieben(when(m.written_at, now, offset)));
    let (id, done) = (m.id.clone(), m.done_at.is_some());
    let busy = RwSignal::new(false);
    let tick = move |()| {
        let id = id.clone();
        busy.set(true);
        spawn_local(async move {
            let answer = meldung::set_done(&id, !done).await;
            busy.try_set(false);
            match answer {
                Ok(m) => set.run(m),
                Err(_) => ui.say(t().meldung_nicht_geaendert()),
            }
        });
    };
    let all = format!("{}\n\n{}\n{}\n{}", m.text, m.version, m.geraet, log.clone().unwrap_or_default());
    let copy = move |()| {
        crate::platform::copy(all.clone(), move |ok| if ok { ui.note(t().meldung_kopiert()) } else { ui.say(t().meldung_kopieren_ging_nicht()) });
    };
    view! {
        <div class="stack">
            <p class="meldung-text">{m.text.clone()}</p>
            <ul class="list">
                <Row
                    headline=when(m.at, now, offset)
                    support=written.unwrap_or_else(|| crate::model::words::ago(now.saturating_sub(m.at)))
                    lead=Lead::Icon(IconName::Later)
                />
                <Row headline=m.geraet.clone() support=version(&m.version).to_string() lead=Lead::Icon(IconName::Info) />
            </ul>
            {(!noticed.is_empty()).then(|| view! { <List heading=t().meldung_aufgefallen()>{noticed}</List> })}
            {log
                .zip(lines)
                .map(|(log, n)| {
                    view! {
                        <ul class="list">
                            <Row headline=t().meldung_alle_logs() support=t().meldung_eintraege(n) lead=Lead::Icon(IconName::Chart) on_click=move |()| on_log.run(log.clone())>
                                <Icon name=IconName::Chevron />
                            </Row>
                        </ul>
                    }
                })}
            <Actions>
                <IconButton icon=IconName::Clipboard label=t().meldung_kopieren() tone=Tone::Tonal on_click=copy />
                <Button
                    label=if done { t().meldung_wieder_oeffnen() } else { t().meldung_erledigt() }
                    tone=if done { Tone::Tonal } else { Tone::Filled }
                    icon=if done { IconName::Undo } else { IconName::Check }
                    busy=busy
                    on_click=tick
                />
            </Actions>
        </div>
    }
}
