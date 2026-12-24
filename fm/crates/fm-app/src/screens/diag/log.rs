//! The log (as v5): newest first, filtered by level and area, searched by text; a line opens to its fields. One tap shows what the
//! page before recorded, also when it crashed or was reloaded.
use super::level_icon;
use crate::{diag::kept, model::search::fits, ui::*};
use fm_diag::{Event, Level};
use leptos::prelude::*;

const SHOWN: usize = 200;

#[component]
pub fn Log(#[prop(into)] events: Signal<Vec<Event>>) -> impl IntoView {
    let previous = RwSignal::new(false);
    let level = RwSignal::new(Level::Debug);
    let area = RwSignal::new(String::new());
    let find = RwSignal::new(String::new());
    let older = RwSignal::new(kept::previous());
    leptos::task::spawn_local(async move {
        kept::read_previous().await;
        let _ = older.try_set(kept::previous());
    });
    let source = move || if previous.get() { older.get() } else { events.get() };
    let areas = Memo::new(move |_| {
        let mut a: Vec<String> = source().iter().map(|e| e.area.clone()).collect();
        a.sort();
        a.dedup();
        a
    });
    let shown = Memo::new(move |_| {
        let (lv, ar, q) = (level.get(), area.get(), find.get());
        source()
            .into_iter()
            .rev()
            .filter(|e| {
                e.level >= lv
                    && (ar.is_empty() || e.area == ar)
                    && (q.is_empty() || fits(&format!("{} {} {}", e.area, e.message, e.code.clone().unwrap_or_default()), &q))
            })
            .take(SHOWN)
            .collect::<Vec<_>>()
    });
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    view! {
        <div class="stack tight">
            <div class="chips" data-row="" role="radiogroup" aria-label="Stufe">
                {[(Level::Debug, "Alle"), (Level::Info, "Info"), (Level::Warn, "Warnung"), (Level::Error, "Fehler")]
                    .into_iter()
                    .map(|(l, name)| view! { <Chip label=name selected=Signal::derive(move || level.get() == l) on_click=move |()| level.set(l) /> })
                    .collect_view()}
            </div>
            <label class="select-field">
                <span class="label">"Bereich"</span>
                <select aria-label="Bereich" on:change=move |e| area.set(event_target_value(&e))>
                    <option value="" selected=move || area.with(String::is_empty)>"Alle"</option>
                    {move || areas.get().into_iter().map(|a| {
                        let a1 = a.clone();
                        view! { <option value=a.clone() selected=move || area.get() == a1>{a.clone()}</option> }
                    }).collect_view()}
                </select>
            </label>
            <div class="searchbar small">
                <Icon name=IconName::Search />
                <input type="search" placeholder="Im Log suchen" aria-label="Im Log suchen" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
            </div>
            <Chip label="Vorherige Sitzung" icon=IconName::Repeat selected=previous on_click=move |()| previous.update(|p| *p = !*p) />
        </div>
        <ul class="diag-log" aria-label="Log">
            {move || {
                let lines = shown.get();
                if lines.is_empty() {
                    let text = if previous.get() { "Von der vorherigen Sitzung ist dazu nichts aufgehoben." } else { "Nichts gefunden." };
                    return view! { <li class="body muted">{text}</li> }.into_any();
                }
                lines
                    .into_iter()
                    .map(|e| {
                        let class = format!("diag-line {}", e.level.as_str());
                        let fields = e.fields.iter().map(|(k, v)| format!("{k}: {}", super::parts::value(v))).collect::<Vec<_>>().join(" · ");
                        let code = e.code.clone().unwrap_or_default();
                        view! {
                            <li class=class>
                                <details>
                                    <summary>
                                        <Icon name=level_icon(e.level) />
                                        <span class="diag-time">{crate::model::overview::clock(e.t, offset)}</span>
                                        <span class="diag-area">{e.area.clone()}</span>
                                        <span class="diag-msg">{e.message.clone()}</span>
                                    </summary>
                                    <p class="body-s">{if code.is_empty() { fields.clone() } else { format!("{code} · {fields}") }}</p>
                                </details>
                            </li>
                        }
                    })
                    .collect_view()
                    .into_any()
            }}
        </ul>
    }
}
