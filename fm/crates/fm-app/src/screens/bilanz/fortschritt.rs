//! The feed: how far all are together, and every Gebiet with its ended Läufe. A tap opens the timeline of a Gebiet.
use super::{begin_with, moment, AufgabeChoice, Stand};
use crate::{
    app::{
        rights,
        state::{Place, Ui},
    },
    core::Core,
    model::bilanz::{self, FeedRow, FeedRows},
    text::t,
    ui::*,
};
use fm_domain::Aufgabe;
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
}

fn seen(core: Core, aufgabe: Aufgabe, query: &str) -> Option<Seen> {
    core.read(|i| {
        let feed = fm_bilanz::feed(i.device.world(), aufgabe, |blatt| i.device.known_tally(blatt));
        Seen {
            percent: (feed.gesamt.houses > 0).then(|| feed.gesamt.percent()),
            line: bilanz::feed_line(&feed),
            groesse: bilanz::groesse(&feed.groesse),
            missing: feed.unbekannt as u32,
            gebiete: feed.gebiete.iter().map(|z| 1 + z.teile.len()).sum(),
            rows: bilanz::feed_rows(&feed, aufgabe, query, moment),
        }
    })
}

#[component]
pub fn Fortschritt(core: Core, ui: Ui) -> impl IntoView {
    let aufgabe = RwSignal::new(core.peek(|i| begin_with(i.device.world())).unwrap_or(Aufgabe::Verteilen));
    let query = RwSignal::new(String::new());
    let info = Memo::new(move |_| seen(core, aufgabe.get(), &query.get()));
    let compares = Memo::new(move |_| core.read(|i| rights::may_compare(&i.device, crate::core::now())).unwrap_or(false));
    let gebiete = Memo::new(move |_| info.with(|s| s.as_ref().map_or(0, |s| s.gebiete)));
    let of = move |pick: fn(&FeedRows) -> &Vec<FeedRow>| Memo::new(move |_| info.with(|s| s.as_ref().map(|s| pick(&s.rows).clone()).unwrap_or_default()));
    let (open, done) = (of(|r| &r.open), of(|r| &r.done));
    let missing = Memo::new(move |_| info.with(|s| s.as_ref().map_or(0, |s| s.missing)));
    view! {
        <div class="stack bilanz">
            <AufgabeChoice aufgabe=aufgabe />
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
                <Rows ui=ui heading=t().bilanz_in_arbeit() rows=open />
                <Rows ui=ui heading=t().bilanz_fertig() rows=done />
                <Show when=move || open.with(Vec::is_empty) && done.with(Vec::is_empty)>
                    <p class="body muted">{t().allgemein_nichts_gefunden()}</p>
                </Show>
                <Show when=move || compares.get()>
                    <Button label=t().bilanz_auswertung() tone=Tone::Tonal block=true icon=IconName::Chart on_click=move |()| ui.show(Place::Auswertung) />
                </Show>
            </Show>
        </div>
    }
}

#[component]
fn Rows(ui: Ui, heading: String, rows: Memo<Vec<FeedRow>>) -> impl IntoView {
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
                            view! {
                                <Row headline=row.name support=row.line on_click=move |()| ui.show(Place::Verlauf(blatt.clone()))>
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
