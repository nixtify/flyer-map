//! How far everybody is and what it took (FEATURES.md W11): the feed of all Gebiete, the timeline of one, and the comparison for the Leitung. The numbers
//! come from `fm-bilanz`, their words from `model/bilanz.rs`. No view here says who did how much.
mod auswertung;
mod fortschritt;
mod karte;
mod tage;
mod zeitleiste;

pub use auswertung::Auswertung;
pub use fortschritt::Fortschritt;
pub use karte::VerlaufKarte;
pub use zeitleiste::{hold, Zeitleiste};

use crate::{model::bilanz::Moment, text::t, ui::*};
use fm_domain::{Aufgabe, GebietId, World};
use leptos::prelude::*;
use std::cell::{Cell, RefCell};

/// The clock on the wall at that time, summer time included.
pub(crate) fn moment(ms: u64) -> Moment {
    let d = js_sys::Date::new(&(ms as f64).into());
    Moment { year: d.get_full_year(), month: d.get_month() + 1, day: d.get_date(), hour: d.get_hours(), minute: d.get_minutes() }
}

thread_local! {
    /// The task looked at last: the pages of the Bilanz go on with it.
    static AUFGABE: Cell<Option<Aufgabe>> = const { Cell::new(None) };
    /// The Gebiet chosen to stand beside the feed, and the one the person worked in then.
    static GEBIET: RefCell<Option<(GebietId, Option<GebietId>)>> = const { RefCell::new(None) };
}

/// The task to begin with: the one looked at last, else the one that is going on (Verteilen, when both are).
fn begin_with(world: &World) -> Aufgabe {
    let collects = world.rahmen.runs(Aufgabe::Einsammeln) && !world.rahmen.runs(Aufgabe::Verteilen);
    AUFGABE.get().unwrap_or(if collects { Aufgabe::Einsammeln } else { Aufgabe::Verteilen })
}

/// The Gebiet the feed comes back with: the chosen one, until the person works somewhere else.
fn gebiet_to_begin_with(working: Option<GebietId>) -> Option<GebietId> {
    let chosen = GEBIET.with_borrow(|g| g.clone().filter(|(_, then)| working.is_none() || *then == working).map(|(chosen, _)| chosen));
    chosen.or(working)
}

/// Which of the two tasks.
#[component]
fn AufgabeChoice(aufgabe: RwSignal<Aufgabe>) -> impl IntoView {
    view! {
        <Choice
            label=t().bilanz_aufgabe()
            tonal=true
            options=vec![(Aufgabe::Verteilen, t().bilanz_verteilen(), None), (Aufgabe::Einsammeln, t().bilanz_einsammeln(), None)]
            value=aufgabe
            on_change=move |a| {
                AUFGABE.set(Some(a));
                aufgabe.set(a);
            }
        />
    }
}

/// The large number over a page: how much, of how many, and how large that is.
#[component]
fn Stand(#[prop(into)] percent: Signal<Option<u32>>, #[prop(into)] line: Signal<String>, #[prop(into)] groesse: Signal<String>) -> impl IntoView {
    view! {
        <div class="bilanz-stand">
            <span class="bilanz-zahl">{move || percent.get().map_or_else(|| "–".to_string(), |p| t().bilanz_prozent(p))}</span>
            <span class="bilanz-von">
                <span>{move || line.get()}</span>
                <span>{move || groesse.get()}</span>
            </span>
        </div>
    }
}
