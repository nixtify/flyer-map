//! The timeline of one Gebiet in one task: a point for every Lauf, with its time, its people and its share. The shares add up to the number on top.
use super::{moment, Stand};
use crate::{
    app::{
        actions,
        state::{Form, Place, Ui},
    },
    core::Core,
    model::{
        bilanz::{self, Punkt},
        lauffarben::{Gefaerbt, NEUTRAL},
    },
    platform,
    text::t,
    ui::*,
};
use fm_bilanz::{houses, verlauf, Groesse};
use fm_domain::{Action, BlattId, LaufId, Sheet};
use leptos::prelude::*;

/// Where a desktop keeps whether the Läufe have a colour each.
const FARBEN: &str = "fm-laeufe-farbig";

#[derive(Clone, PartialEq)]
pub(super) struct Seen {
    percent: Option<u32>,
    line: String,
    groesse: String,
    /// The parts of the bar, in percent and with their colour. In one piece while only the whole is known.
    teile: Vec<(u32, u8)>,
    pub(super) punkte: Vec<Punkt>,
    pub(super) shares: Shares,
}

/// Are the shares of the Läufe there, and if not, why?
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shares {
    Known,
    Loading,
    Offline,
    /// The marks are for the Gruppe of the Gebiet.
    NotYours,
}

pub(super) fn seen(core: Core, blatt: &BlattId, online: bool) -> Option<Seen> {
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
            teile: if held { bilanz::teile(&v) } else { stand.map(|p| (p.percent(), NEUTRAL)).into_iter().filter(|(p, _)| *p > 0).collect() },
            punkte: bilanz::punkte(&v, held, moment(crate::core::now()), moment),
            shares,
        })
    })
    .flatten()
}

/// The page holds the marks of the Gebiet while it is open, unless they are not for this person.
pub fn hold(core: Core, blatt: BlattId) {
    if !core.peek(|i| i.device.may_in(Action::Read, &blatt, crate::core::now())).unwrap_or(false) {
        return;
    }
    core.open_blatt(&blatt);
    // (only when the next page is there: it may need the same marks, and without the network they would not come again)
    on_cleanup(move || leptos::task::spawn_local(async move { core.close_blatt(&blatt) }));
}

#[component]
pub fn Zeitleiste(core: Core, ui: Ui, blatt: BlattId) -> impl IntoView {
    hold(core, blatt.clone());
    let online = crate::platform::online_signal();
    let here = StoredValue::new(blatt.clone());
    let farben = RwSignal::new(platform::kept(FARBEN).is_some_and(|kept| kept == "1"));
    let nur = RwSignal::new(None::<LaufId>);
    let info = Memo::new({
        let blatt = blatt.clone();
        move |_| seen(core, &blatt, online.get())
    });
    let shares = Memo::new(move |_| info.with(|s| s.as_ref().map_or(Shares::Loading, |s| s.shares)));
    let punkte = Memo::new(move |_| info.with(|s| s.as_ref().map(|s| s.punkte.clone()).unwrap_or_default()));
    let teile = Memo::new(move |_| info.with(|s| s.as_ref().map(|s| s.teile.clone()).unwrap_or_default()));
    let map_beside = ui.form.get_untracked() == Form::Desktop;
    let offered = Memo::new(move |_| shares.get() == Shares::Known && punkte.with(|p| p.iter().any(|p| p.lauf.is_some())));
    let farbig = Memo::new(move |_| map_beside && offered.get() && farben.get());
    Effect::new(move |_| ui.laeufe.set(farbig.get().then(|| Gefaerbt { blatt: blatt.clone(), nur: nur.get() })));
    on_cleanup(move || ui.laeufe.set(None));
    // on a desktop the map stands beside and takes the colours; on a phone it has to come forth first
    let turn = move |()| {
        let show = || here.with_value(|blatt| actions::show_gebiet(core, ui, &blatt.gebiet));
        if !map_beside {
            ui.show(Place::VerlaufKarte(here.get_value()));
            show();
            return;
        }
        farben.update(|on| *on = !*on);
        platform::keep(FARBEN, if farben.get_untracked() { "1" } else { "0" });
        if farben.get_untracked() {
            show();
        }
    };
    view! {
        <Show
            when=move || info.with(Option::is_some)
            fallback=|| view! { <p class="body muted">{t().allgemein_nichts_gefunden()}</p> }
        >
            <div class="stack bilanz" class:farbig=move || farbig.get()>
                <Stand
                    percent=Signal::derive(move || info.with(|s| s.as_ref().and_then(|s| s.percent)))
                    line=Signal::derive(move || info.with(|s| s.as_ref().map(|s| s.line.clone()).unwrap_or_default()))
                    groesse=Signal::derive(move || info.with(|s| s.as_ref().map(|s| s.groesse.clone()).unwrap_or_default()))
                />
                <div class="bilanz-balken-zeile">
                    <div class="bilanz-leiste" aria-hidden="true">
                        // the whole as long as its number, and in it the parts by their share
                        <div style=move || format!("width:{}%", teile.with(|t| t.iter().map(|(p, _)| p).sum::<u32>()))>
                            {move || teile.get().into_iter().map(|(p, farbe)| view! { <span style=format!("flex-grow:{p};--farbe:var(--lauf-{farbe})")></span> }).collect_view()}
                        </div>
                    </div>
                    <Show when=move || offered.get()>
                        {if map_beside {
                            view! { <IconButton icon=IconName::Palette label=t().bilanz_auf_der_karte() pressed=farbig on_click=turn /> }.into_any()
                        } else {
                            view! { <IconButton icon=IconName::Palette label=t().bilanz_auf_der_karte() tone=Tone::Tonal on_click=turn /> }.into_any()
                        }}
                    </Show>
                </div>
                {move || view! { <SharesNote shares=shares.get() /> }}
                <Show
                    when=move || !punkte.with(Vec::is_empty)
                    fallback=|| view! { <Empty icon=IconName::Flag title=t().bilanz_verlauf_leer() /> }
                >
                    <Punkte punkte=punkte nur=nur on_tap=move |lauf| ui.show(Place::Lauf(lauf)) />
                </Show>
            </div>
        </Show>
    }
}

/// Why the shares of the Läufe are not there yet.
#[component]
pub(super) fn SharesNote(shares: Shares) -> impl IntoView {
    match shares {
        Shares::Known | Shares::NotYours => ().into_any(),
        Shares::Loading => {
            view! { <div class="row"><Loading size=LoadingSize::Small /><span class="body muted">{t().allgemein_laedt()}</span></div> }.into_any()
        }
        Shares::Offline => view! { <p class="body muted">{t().bilanz_ohne_netz()}</p> }.into_any(),
    }
}

/// The points on their line. `nur` is the Lauf whose houses the map shows alone: the one the mouse or the keyboard is on, or, where a tap picks
/// (`picks`), the one tapped.
#[component]
pub(super) fn Punkte(
    punkte: Memo<Vec<Punkt>>,
    nur: RwSignal<Option<LaufId>>,
    #[prop(optional)] picks: bool,
    #[prop(into)] on_tap: Callback<LaufId>,
) -> impl IntoView {
    view! {
        <ol class="zeitleiste" aria-label=t().bilanz_verlauf()>
            <For each=move || punkte.get() key=|p| p.clone() let:punkt>
                <li><PunktRow punkt=punkt nur=nur picks=picks on_tap=on_tap /></li>
            </For>
        </ol>
    }
}

#[component]
fn PunktRow(punkt: Punkt, nur: RwSignal<Option<LaufId>>, picks: bool, on_tap: Callback<LaufId>) -> impl IntoView {
    let Punkt { lauf, under_way, zurueck, title, line, plus, houses, farbe } = punkt;
    let inner = view! {
        <span class="zeit-punkt" class:laeuft=under_way class:zurueck=zurueck style=format!("--farbe:var(--lauf-{farbe})") aria-hidden="true"></span>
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
    let Some(lauf) = lauf else { return view! { <div class="zeit klein">{inner}</div> }.into_any() };
    let lauf = StoredValue::new(lauf);
    let point_at = move |on: bool| {
        if !picks {
            nur.set(on.then(|| lauf.get_value()));
        }
    };
    let pressed = move || picks.then(|| nur.with(|n| lauf.with_value(|l| n.as_ref() == Some(l))).to_string());
    view! {
        <button
            type="button"
            class="zeit state"
            aria-pressed=pressed
            on:click=move |_| on_tap.run(lauf.get_value())
            on:mouseenter=move |_| point_at(true)
            on:mouseleave=move |_| point_at(false)
            on:focus=move |_| point_at(true)
            on:blur=move |_| point_at(false)
        >
            {inner}
        </button>
    }
    .into_any()
}
