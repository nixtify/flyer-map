//! The timeline of one Gebiet in one task: a point for every Lauf, with its time, its people and its share. The shares add up to the number on top.
use super::{moment, Stand};
use crate::{
    app::state::{Place, Ui},
    core::Core,
    model::bilanz::{self, Punkt},
    text::t,
    ui::*,
};
use fm_bilanz::{houses, verlauf, Groesse};
use fm_domain::{Action, BlattId, GebietId, Sheet};
use leptos::prelude::*;

#[derive(Clone, PartialEq)]
struct Seen {
    percent: Option<u32>,
    line: String,
    groesse: String,
    /// The shares in percent, oldest first: the parts of the bar. In one piece while only the whole is known.
    teile: Vec<u32>,
    punkte: Vec<Punkt>,
    shares: Shares,
}

/// Are the shares of the Läufe there, and if not, why?
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shares {
    Known,
    Loading,
    Offline,
    /// The marks are for the Gruppe of the Gebiet.
    NotYours,
}

fn seen(core: Core, blatt: &BlattId, online: bool) -> Option<Seen> {
    core.read(|i| {
        let world = i.device.world();
        let gebiet = world.gebiet(&blatt.gebiet)?;
        let houses = houses(gebiet);
        // the Läufe are known at once, their shares when the marks are there; how far it is the server says in the meantime
        let sheet = i.device.sheet(blatt);
        let held = sheet.is_some() && houses > 0;
        let v = verlauf(world, blatt, sheet.as_ref().unwrap_or(&Sheet::default()), houses, i.device.server_time(crate::core::now()));
        let shares = if sheet.is_some() {
            Shares::Known
        } else if !i.device.may_in(Action::Read, blatt, crate::core::now()) {
            Shares::NotYours
        } else if online {
            Shares::Loading
        } else {
            Shares::Offline
        };
        let stand = crate::model::overview::counted(&i.device, blatt, houses).filter(|p| p.houses > 0);
        Some(Seen {
            // (of a Gebiet without a map only the word is known)
            percent: stand.map(|p| p.percent()).or(v.meldung.map(|_| 100)),
            line: match stand {
                Some(p) => bilanz::stand(&p),
                None if v.meldung.is_some() => t().bilanz_gemeldet(),
                None => t().bilanz_stand_fehlt(),
            },
            groesse: bilanz::groesse(&Groesse::of(gebiet)),
            teile: if held {
                v.eintraege.iter().map(|e| e.anteil.percent).chain([v.uebrige.percent]).chain(v.meldung.map(|m| m.anteil.percent)).filter(|p| *p > 0).collect()
            } else {
                stand.map(|p| p.percent()).into_iter().filter(|p| *p > 0).collect()
            },
            punkte: bilanz::punkte(&v, held, moment(crate::core::now()), moment),
            shares,
        })
    })
    .flatten()
}

/// The page holds the marks of the Gebiet while it is open, unless something else holds them anyway or they are not for this person. Who stops
/// working there lets go of them: then the page takes them.
pub fn hold(core: Core, ui: Ui, blatt: BlattId) {
    let held = StoredValue::new(false);
    let works_there = {
        let blatt = blatt.clone();
        move |working: Option<GebietId>| working.is_some_and(|g| BlattId::own(&g) == blatt)
    };
    Effect::new({
        let blatt = blatt.clone();
        move |_| {
            ui.working.track();
            if core.peek(|i| !i.device.opened().contains(&blatt) && i.device.may_in(Action::Read, &blatt, crate::core::now())).unwrap_or(false) {
                core.open_blatt(&blatt);
                held.set_value(true);
            }
        }
    });
    on_cleanup(move || {
        if held.get_value() && !works_there(ui.working.get_untracked()) {
            core.close_blatt(&blatt);
        }
    });
}

#[component]
pub fn Zeitleiste(core: Core, ui: Ui, blatt: BlattId) -> impl IntoView {
    hold(core, ui, blatt.clone());
    let online = crate::platform::online_signal();
    let info = Memo::new(move |_| seen(core, &blatt, online.get()));
    let shares = Memo::new(move |_| info.with(|s| s.as_ref().map_or(Shares::Loading, |s| s.shares)));
    let punkte = Memo::new(move |_| info.with(|s| s.as_ref().map(|s| s.punkte.clone()).unwrap_or_default()));
    let teile = Memo::new(move |_| info.with(|s| s.as_ref().map(|s| s.teile.clone()).unwrap_or_default()));
    view! {
        <Show
            when=move || info.with(Option::is_some)
            fallback=|| view! { <p class="body muted">{t().allgemein_nichts_gefunden()}</p> }
        >
            <div class="stack bilanz">
                <Stand
                    percent=Signal::derive(move || info.with(|s| s.as_ref().and_then(|s| s.percent)))
                    line=Signal::derive(move || info.with(|s| s.as_ref().map(|s| s.line.clone()).unwrap_or_default()))
                    groesse=Signal::derive(move || info.with(|s| s.as_ref().map(|s| s.groesse.clone()).unwrap_or_default()))
                />
                <div class="bilanz-leiste" aria-hidden="true">
                    // the whole as long as its number, and in it the parts by their share
                    <div style=move || format!("width:{}%", teile.with(|t| t.iter().sum::<u32>()))>
                        {move || teile.get().into_iter().map(|p| view! { <span style=format!("flex-grow:{p}")></span> }).collect_view()}
                    </div>
                </div>
                {move || match shares.get() {
                    Shares::Known | Shares::NotYours => ().into_any(),
                    Shares::Loading => view! { <div class="row"><Loading size=LoadingSize::Small /><span class="body muted">{t().allgemein_laedt()}</span></div> }.into_any(),
                    Shares::Offline => view! { <p class="body muted">{t().bilanz_ohne_netz()}</p> }.into_any(),
                }}
                <Show
                    when=move || !punkte.with(Vec::is_empty)
                    fallback=|| view! { <Empty icon=IconName::Flag title=t().bilanz_verlauf_leer() /> }
                >
                    <ol class="zeitleiste" aria-label=t().bilanz_verlauf()>
                        <For each=move || punkte.get() key=|p| p.clone() let:punkt>
                            <li><PunktRow ui=ui punkt=punkt /></li>
                        </For>
                    </ol>
                </Show>
            </div>
        </Show>
    }
}

/// A Lauf opens its page.
#[component]
fn PunktRow(ui: Ui, punkt: Punkt) -> impl IntoView {
    let Punkt { lauf, under_way, title, line, plus, houses } = punkt;
    let inner = view! {
        <span class="zeit-punkt" class:laeuft=under_way aria-hidden="true"></span>
        <span class="list-text">
            <span class="zeit-wann">{title}</span>
            {(!line.is_empty()).then(|| view! { <span class="list-support">{line}</span> })}
        </span>
        {plus.map(|plus| view! {
            <span class="zeit-anteil">
                <span class="zeit-plus">{plus}</span>
                <span class="list-support">{t().allgemein_haeuser(houses)}</span>
            </span>
        })}
    };
    match lauf {
        Some(lauf) => view! {
            <button type="button" class="zeit state" on:click=move |_| ui.show(Place::Lauf(lauf.clone()))>{inner}</button>
        }
        .into_any(),
        None => view! { <div class="zeit klein">{inner}</div> }.into_any(),
    }
}
