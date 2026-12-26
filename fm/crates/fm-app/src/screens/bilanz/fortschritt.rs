//! The feed: how far all are together, and every Gebiet with its ended Läufe. A tap opens the timeline of a Gebiet; on a desktop that stands beside
//! the feed, and the map shows the Gebiet.
use super::{begin_with, gebiet_to_begin_with, moment, tage::Tage, AufgabeChoice, Stand, Zeitleiste, GEBIET};
use crate::{
    app::{
        actions, rights,
        state::{Feeding, Form, Place, Ui},
    },
    core::Core,
    model::{
        bilanz::{self, FeedRow, FeedRows, LaufRow},
        search,
    },
    platform,
    text::t,
    ui::*,
};
use fm_domain::{Aufgabe, BlattId, GebietId};
use leptos::prelude::*;

/// From so many Gebiete on there is a field to find one (design manifest §2.3).
pub(super) const SEARCH_FROM: usize = 8;

#[derive(Clone, PartialEq)]
struct Seen {
    percent: Option<u32>,
    line: String,
    groesse: String,
    /// How many Gebiete are not in it.
    missing: u32,
    gebiete: usize,
    rows: FeedRows,
    /// Where something happened last.
    lately: Option<GebietId>,
    /// By day; only there while that is looked at.
    laeufe: Vec<LaufRow>,
    /// How many Läufe ended and were taken back.
    zurueck: usize,
}

/// Where the device keeps whether the feed stands by day.
const NACH_TAG: &str = "fm-fortschritt-nach-tag";

fn seen(core: Core, aufgabe: Aufgabe, nach_tag: bool) -> Option<Seen> {
    core.read(|i| {
        let feed = fm_bilanz::feed(i.device.world(), aufgabe, |blatt| i.device.known_tally(blatt));
        Seen {
            percent: (feed.gesamt.houses > 0).then(|| feed.gesamt.percent()),
            line: bilanz::feed_line(&feed),
            groesse: bilanz::groesse(&feed.groesse),
            missing: feed.unbekannt as u32,
            gebiete: feed.gebiete.iter().map(|z| 1 + z.teile.len()).sum(),
            rows: bilanz::feed_rows(&feed, aufgabe, moment),
            lately: bilanz::lately(&feed),
            laeufe: if nach_tag { bilanz::lauf_rows(&feed, moment(crate::core::now()), moment) } else { Vec::new() },
            zurueck: fm_bilanz::zurueckgenommen(i.device.world(), aufgabe).count(),
        }
    })
}

#[component]
pub fn Fortschritt(core: Core, ui: Ui) -> impl IntoView {
    let aufgabe = RwSignal::new(core.peek(|i| begin_with(i.device.world())).unwrap_or(Aufgabe::Verteilen));
    let query = RwSignal::new(String::new());
    let nach_tag = RwSignal::new(platform::kept(NACH_TAG).is_some_and(|kept| kept == "1"));
    let info = Memo::new(move |_| seen(core, aufgabe.get(), nach_tag.get()));
    let compares = Memo::new(move |_| core.read(|i| rights::may_compare(&i.device, crate::core::now())).unwrap_or(false));
    let gebiete = Memo::new(move |_| info.with(|s| s.as_ref().map_or(0, |s| s.gebiete)));
    let rows = Memo::new(move |_| info.with(|s| s.as_ref().map(|s| s.rows.clone().fitting(&query.get())).unwrap_or_default()));
    let (open, done) = (Memo::new(move |_| rows.with(|r| r.open.clone())), Memo::new(move |_| rows.with(|r| r.done.clone())));
    let laeufe = Memo::new(move |_| {
        let mut rows = info.with(|s| s.as_ref().map(|s| s.laeufe.clone()).unwrap_or_default());
        query.with(|q| rows.retain(|row| search::fits(&row.name, q)));
        rows
    });
    let beside = ui.form.get_untracked() == Form::Desktop;
    let wanted = RwSignal::new(gebiet_to_begin_with(ui.working.get_untracked()));
    let chosen = Memo::new(move |_| {
        let row = |s: &Seen| s.rows.chosen(wanted.get().as_ref().or(s.lately.as_ref())).map(|row| (row.blatt.clone(), row.name.clone()));
        beside.then(|| info.with(|s| s.as_ref().and_then(row))).flatten()
    });
    let shown = Memo::new(move |_| chosen.with(|c| c.as_ref().map(|(blatt, _)| blatt.gebiet.clone())));
    Effect::new(move |_| {
        if let Some(gebiet) = shown.get() {
            actions::show_gebiet(core, ui, &gebiet);
            // the one it began with stays when somebody begins elsewhere
            if wanted.with_untracked(Option::is_none) {
                wanted.set(Some(gebiet));
            }
        }
    });
    if beside {
        Effect::new(move |_| ui.feeding.set(Some(Feeding { aufgabe: aufgabe.get(), gebiet: shown.get() })));
        on_cleanup(move || ui.feeding.set(None));
    }
    let choose = Callback::new(move |blatt: BlattId| {
        if beside {
            GEBIET.set(Some((blatt.gebiet.clone(), ui.working.get_untracked())));
            wanted.set(Some(blatt.gebiet));
        } else {
            ui.show(Place::Verlauf(blatt));
        }
    });
    // on a desktop the Lauf that was tapped stays marked as long as its Gebiet stands beside the feed
    let tapped = RwSignal::new(None::<LaufRow>);
    let marked = Signal::derive(move || tapped.get().filter(|row| shown.with(|g| g.as_ref() == Some(&row.blatt.gebiet))).map(|row| row.lauf));
    let choose_lauf = Callback::new(move |row: LaufRow| {
        if beside {
            choose.run(row.blatt.clone());
            tapped.set(Some(row));
        } else {
            ui.show(Place::Lauf(row.lauf));
        }
    });
    let turn = move |()| {
        nach_tag.update(|on| *on = !*on);
        platform::keep(NACH_TAG, if nach_tag.get_untracked() { "1" } else { "0" });
    };
    let acts = Signal::derive(move || {
        let compare = || Act::new(IconName::Chart, t().bilanz_auswertung(), move || ui.show(Place::Auswertung)).words(t().bilanz_auswertung());
        (compares.get() && gebiete.get() != 0).then(compare).into_iter().collect::<Vec<_>>()
    });
    let nothing = Memo::new(move |_| if nach_tag.get() { laeufe.with(Vec::is_empty) } else { open.with(Vec::is_empty) && done.with(Vec::is_empty) });
    let none_counts = Memo::new(move |_| info.with(|s| s.as_ref().filter(|s| nach_tag.get() && s.laeufe.is_empty()).map(|s| bilanz::keiner_zaehlt(s.zurueck))));
    let missing = Memo::new(move |_| info.with(|s| s.as_ref().map_or(0, |s| s.missing)));
    view! {
        <div class="stack bilanz" class:bilanz-breit=beside>
            <div class="stack">
                <div class="bilanz-wahl">
                    <AufgabeChoice aufgabe=aufgabe />
                    <IconButton icon=IconName::Later label=t().bilanz_nach_tag() pressed=nach_tag on_click=turn />
                </div>
                <Show
                    when=move || gebiete.get() != 0
                    fallback=|| view! { <Empty icon=IconName::MapPin title=t().bilanz_kein_gebiet() /> }
                >
                    <Stand
                        percent=Signal::derive(move || info.with(|s| s.as_ref().and_then(|s| s.percent)))
                        line=Signal::derive(move || info.with(|s| s.as_ref().map(|s| s.line.clone()).unwrap_or_default()))
                        groesse=Signal::derive(move || info.with(|s| s.as_ref().map(|s| s.groesse.clone()).unwrap_or_default()))
                    />
                    <Show when=move || missing.get() != 0>
                        <p class="body muted">{move || t().bilanz_fehlen(missing.get())}</p>
                    </Show>
                    <Show when=move || SEARCH_FROM <= gebiete.get()>
                        <TextField label=t().bilanz_suchen() value=query on_input=move |q| query.set(q) icon=IconName::Search />
                    </Show>
                    <Show
                        when=move || nach_tag.get()
                        fallback=move || view! {
                            <Rows heading=t().bilanz_in_arbeit() rows=open chosen=shown on_choose=choose />
                            <Rows heading=t().bilanz_fertig() rows=done chosen=shown on_choose=choose />
                        }
                    >
                        <Tage rows=laeufe beside=beside chosen=marked on_choose=choose_lauf />
                    </Show>
                    <Show when=move || nothing.get()>
                        <p class="body muted">{move || none_counts.get().unwrap_or_else(|| t().allgemein_nichts_gefunden())}</p>
                    </Show>
                </Show>
            </div>
            {move || chosen.get().map(|(blatt, name)| view! {
                <section class="bilanz-daneben" aria-label=name.clone()>
                    <h3 class="title">{name.clone()}</h3>
                    <Zeitleiste core=core ui=ui blatt=blatt />
                </section>
            })}
            <Acts acts=acts />
        </div>
    }
}

#[component]
fn Rows(heading: String, rows: Memo<Vec<FeedRow>>, chosen: Memo<Option<GebietId>>, on_choose: Callback<BlattId>) -> impl IntoView {
    let shown = RwSignal::new(ROWS);
    let heading = StoredValue::new(heading);
    view! {
        <Show when=move || !rows.with(Vec::is_empty)>
            <section>
                <h3 class="list-heading">{heading.get_value()}</h3>
                <ul class="list" aria-label=heading.get_value()>
                    <For each=move || rows.with(|r| r.iter().take(shown.get()).cloned().collect::<Vec<_>>()) key=|r| r.clone() let:row>
                        {
                            let blatt = row.blatt.clone();
                            let gebiet = blatt.gebiet.clone();
                            let selected = Signal::derive(move || chosen.with(|c| c.as_ref() == Some(&gebiet)));
                            view! {
                                <Row headline=row.name support=row.line selected=selected on_click=move |()| on_choose.run(blatt.clone())>
                                    {match row.percent {
                                        Some(p) => view! { <Ring value=p meter=Meter::Done /><span class="sr-only">{t().bilanz_prozent(p)}</span> }.into_any(),
                                        None => view! { <span aria-hidden="true">"–"</span> }.into_any(),
                                    }}
                                </Row>
                            }
                        }
                    </For>
                </ul>
                <More total=Signal::derive(move || rows.with(Vec::len)) shown=shown />
            </section>
        </Show>
    }
}
