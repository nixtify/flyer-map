//! The Gebiete of a Gruppe. Whoever may hand Gebiete over sees every one that can belong to it: a tap gives it to this Gruppe or takes it back (it then
//! belongs to none). The others see those of the Gruppe.
use super::Seite;
use crate::{
    core::Core,
    model::{
        einladen::SEARCH_FROM,
        search::{fits, natural},
    },
    text::t,
    ui::*,
};
use fm_domain::{Art, Body, GebietId, GebietIn, GruppeId};
use leptos::prelude::*;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Zeile {
    id: GebietId,
    name: String,
    /// The name of the Gruppe that has it now, if another one does.
    other: Option<String>,
    mine: bool,
    /// May the person hand it over?
    may: bool,
}

/// How many are in it for whatever task: with one of them it is not deleted.
pub fn left_in(core: Core, id: &GruppeId) -> usize {
    core.read(|i| i.device.world().gebiete.values().filter(|h| !h.deleted && [&h.value.gruppe, &h.value.einsammeln].contains(&&Some(id.clone()))).count())
        .unwrap_or(0)
}

/// How many it has.
pub fn of(core: Core, id: &GruppeId) -> usize {
    core.read(|i| i.device.world().gebiete.values().filter(|h| !h.deleted && h.value.art == Art::Austeilen && h.value.gruppe.as_ref() == Some(id)).count())
        .unwrap_or(0)
}

/// Those of `first` first, then by name.
fn all(core: Core, id: &GruppeId, first: &[GebietId]) -> Vec<Zeile> {
    let zeilen = core.read(|i| {
        let w = i.device.world();
        let zeile = |g: &fm_domain::Gebiet| {
            let mine = g.gruppe.as_ref() == Some(id);
            let other = g.gruppe.as_ref().filter(|_| !mine).and_then(|x| w.gruppe(x)).map(|x| x.name.clone());
            let may = i.device.may_give(&g.id, (!mine).then_some(id), crate::core::now());
            Zeile { id: g.id.clone(), name: g.name.clone(), other, mine, may }
        };
        w.gebiete.values().filter(|h| !h.deleted && h.value.art == Art::Austeilen).map(|h| zeile(&h.value)).filter(|z| z.mine || z.may).collect::<Vec<_>>()
    });
    let mut zeilen = zeilen.unwrap_or_default();
    zeilen.sort_by(|a, b| first.contains(&b.id).cmp(&first.contains(&a.id)).then_with(|| natural(&a.name, &b.name)));
    zeilen
}

#[component]
pub fn Gebiete(seite: Seite) -> impl IntoView {
    let (find, shown) = (RwSignal::new(String::new()), RwSignal::new(ROWS));
    // (in the order of when the page was opened: a line that was tapped stays under the finger)
    let first: Vec<GebietId> = untrack(|| all(seite.core, &seite.id.get_value(), &[])).into_iter().filter(|z| z.mine).map(|z| z.id).collect();
    let zeilen = Memo::new(move |_| all(seite.core, &seite.id.get_value(), &first));
    let fitting = Memo::new(move |_| find.with(|q| zeilen.with(|z| z.iter().filter(|z| fits(&z.name, q)).cloned().collect::<Vec<_>>())));
    let hand = move |id: &GebietId, to: Option<GruppeId>| {
        if let Some(g) = seite.core.peek(|i| i.device.world().gebiet(id).cloned()).flatten() {
            seite.act(Body::Gebiet { gebiet: GebietIn { gruppe: to, ..GebietIn::of(&g) } });
        }
    };
    let row = move |z: Zeile| {
        let mine = z.mine;
        if !z.may {
            return view! { <Row headline=z.name lead=Lead::Icon(IconName::MapPin) /> }.into_any();
        }
        let support = if mine { t().gruppe_gebiet_hier() } else { z.other.map_or_else(|| t().gruppe_gebiet_frei(), |g| t().navigation_gruppe_name(g)) };
        view! {
            <li>
                <button
                    type="button"
                    class="list-item two state pick-row"
                    role="checkbox"
                    aria-checked=mine.to_string()
                    on:click=move |_| hand(&z.id, (!mine).then(|| seite.id.get_value()))
                >
                    <span class="check-box" aria-hidden="true"><Icon name=IconName::Check /></span>
                    <span class="list-text">
                        <span class="list-headline">{z.name.clone()}</span>
                        <span class="list-support">{support}</span>
                    </span>
                </button>
            </li>
        }
        .into_any()
    };
    let drawn = Memo::new(move |_| fitting.with(|f| f.iter().take(shown.get()).cloned().collect::<Vec<_>>()));
    view! {
        <div class="stack gruppe-sheet">
            <Show when=move || zeilen.with(|z| z.len() >= SEARCH_FROM)><SearchField label=t().gruppe_gebiet_suchen() value=find /></Show>
            <Show when=move || fitting.with(Vec::is_empty)><p class="body muted">{t().allgemein_nichts_gefunden()}</p></Show>
            <ul class="list" aria-label=t().gruppe_gebiete()>
                <For each=move || drawn.get() key=|z| z.clone() children=row />
            </ul>
            <More total=Signal::derive(move || fitting.with(Vec::len)) shown=shown />
        </div>
    }
}
