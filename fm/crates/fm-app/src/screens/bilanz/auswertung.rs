//! What the ended Läufe took, for the Leitung: hours, houses, the pace per Gruppe or Gebiet, how many go out together, and all of it as a table to keep.
//! Raw numbers with what they rest on; nobody is compared as a person.
use super::{begin_with, fortschritt::SEARCH_FROM, moment, AufgabeChoice};
use crate::{
    core::Core,
    model::{
        bilanz::{self, Vergleich},
        search,
    },
    text::t,
    ui::*,
};
use fm_bilanz::{auswertung, laeufe_csv, Koepfe};
use fm_domain::Aufgabe;
use leptos::prelude::*;

#[derive(Clone, PartialEq)]
struct Seen {
    laeufe: u32,
    vergessene: u32,
    stunden: String,
    houses: u32,
    gruppen: Vec<Vergleich>,
    gebiete: Vec<Vergleich>,
    /// How many were out, and in how many Läufe.
    personen: Vec<(u16, u32)>,
}

fn seen(core: Core, aufgabe: Aufgabe) -> Option<Seen> {
    core.read(|i| {
        let world = i.device.world();
        let a = auswertung(world, aufgabe);
        let stunden = bilanz::hours(a.gesamt.time.persons);
        Seen {
            laeufe: a.gesamt.laeufe,
            vergessene: a.gesamt.vergessene,
            stunden: if a.gesamt.geschaetzte > 0 { t().bilanz_ungefaehr(stunden) } else { stunden },
            houses: a.gesamt.houses,
            gruppen: bilanz::gruppen(&a, world),
            gebiete: bilanz::gebiete(&a, world),
            personen: a.personen.into_iter().collect(),
        }
    })
}

fn save_table(core: Core, aufgabe: Aufgabe) {
    let t = t();
    let spalten = [
        t.bilanz_spalte_gebiet(),
        t.bilanz_spalte_gruppe(),
        t.bilanz_spalte_beginn(),
        t.bilanz_spalte_bis(),
        t.bilanz_spalte_minuten(),
        t.bilanz_spalte_geschaetzt(),
        t.bilanz_spalte_personen(),
        t.bilanz_spalte_personenstunden(),
        t.bilanz_spalte_haeuser(),
        t.bilanz_spalte_hinweis(),
    ];
    let ohne_gruppe = t.gebiete_ohne_gruppe();
    let vergessen = t.bilanz_vergessen();
    let koepfe = Koepfe { spalten: spalten.each_ref().map(String::as_str), ohne_gruppe: &ohne_gruppe, vergessen: &vergessen };
    let Some(table) = core.peek(|i| laeufe_csv(i.device.world(), aufgabe, &koepfe, |ms| moment(ms).table())) else { return };
    let name = match aufgabe {
        Aufgabe::Verteilen => t.bilanz_datei_verteilen(),
        Aufgabe::Einsammeln => t.bilanz_datei_einsammeln(),
    };
    crate::diag::download(&name, &table);
}

#[component]
pub fn Auswertung(core: Core) -> impl IntoView {
    let aufgabe = RwSignal::new(core.peek(|i| begin_with(i.device.world())).unwrap_or(Aufgabe::Verteilen));
    let by_gebiet = RwSignal::new(false);
    let info = Memo::new(move |_| seen(core, aufgabe.get()));
    let none_counts = move || bilanz::keiner_zaehlt(core.read(|i| fm_bilanz::zurueckgenommen(i.device.world(), aufgabe.get()).count()).unwrap_or(0));
    view! {
        <div class="stack bilanz">
            <AufgabeChoice aufgabe=aufgabe />
            {move || {
                let Some(s) = info.get().filter(|s| s.laeufe > 0) else {
                    return view! { <Empty icon=IconName::Chart title=none_counts() /> }.into_any();
                };
                view! {
                    <div class="stats" data-row="" role="list">
                        <Zahl n=bilanz::number(s.laeufe) of=t().bilanz_laeufe_titel() />
                        <Zahl n=s.stunden of=t().bilanz_personenstunden() />
                        <Zahl n=bilanz::number(s.houses) of=t().bilanz_haeuser() />
                    </div>
                    {(s.vergessene > 0).then(|| view! { <p class="body muted">{t().bilanz_vergessene(s.vergessene)}</p> })}
                    <Tempo gruppen=s.gruppen gebiete=s.gebiete by_gebiet=by_gebiet />
                    <Verteilung personen=s.personen />
                    <Button label=t().bilanz_csv() tone=Tone::Tonal block=true icon=IconName::Download on_click=move |()| save_table(core, aufgabe.get_untracked()) />
                }
                .into_any()
            }}
        </div>
    }
}

#[component]
fn Zahl(n: String, of: String) -> impl IntoView {
    view! { <div class="stat" role="listitem"><span class="stat-n">{n}</span><span class="stat-l">{of}</span></div> }
}

/// How many go out together: a bar for every number of people, as long as the Läufe are many.
#[component]
fn Verteilung(personen: Vec<(u16, u32)>) -> impl IntoView {
    let most = personen.iter().map(|(_, laeufe)| *laeufe).max().unwrap_or(1);
    view! {
        <section>
            <h3 class="list-heading">{t().bilanz_personen_je_lauf()}</h3>
            <ul class="bilanz-verteilung">
                {personen.into_iter().map(|(persons, laeufe)| view! {
                    <li>
                        <span>{t().allgemein_personen(u32::from(persons))}</span>
                        <span class="bilanz-balken" style=format!("--anteil:{}", f64::from(laeufe) / f64::from(most)) aria-hidden="true"></span>
                        <span>{t().bilanz_laeufe(laeufe)}</span>
                    </li>
                }).collect_view()}
            </ul>
        </section>
    }
}

/// The pace, per Gruppe or per Gebiet. Of many there is a field to find one, and not all are drawn at once.
#[component]
fn Tempo(gruppen: Vec<Vergleich>, gebiete: Vec<Vergleich>, by_gebiet: RwSignal<bool>) -> impl IntoView {
    let all = StoredValue::new((gruppen, gebiete));
    let of = move |by_gebiet: bool| all.with_value(|(gruppen, gebiete)| if by_gebiet { gebiete.clone() } else { gruppen.clone() });
    let query = RwSignal::new(String::new());
    let shown = RwSignal::new(ROWS);
    let label = Signal::derive(move || t().gebiete_durchsuchen(if by_gebiet.get() { t().bilanz_gebiete() } else { t().bilanz_gruppen() }));
    let many = Memo::new(move |_| SEARCH_FROM <= of(by_gebiet.get()).len());
    let rows = Memo::new(move |_| {
        let query = if many.get() { query.get() } else { String::new() };
        of(by_gebiet.get()).into_iter().filter(|row| search::fits(&row.name, &query)).collect::<Vec<_>>()
    });
    view! {
        <section>
            <h3 class="list-heading">{t().bilanz_tempo()}</h3>
            <Choice
                label=t().bilanz_vergleich()
                tonal=true
                options=vec![(false, t().bilanz_gruppen(), None), (true, t().bilanz_gebiete(), None)]
                value=by_gebiet
                on_change=move |v| {
                    query.set(String::new());
                    shown.set(ROWS);
                    by_gebiet.set(v);
                }
            />
            <Show when=move || many.get()>
                <TextField label=label value=query on_input=move |q| query.set(q) icon=IconName::Search />
            </Show>
            <ul class="list bilanz-vergleich">
                <For each=move || rows.with(|r| r.iter().take(shown.get()).cloned().enumerate().collect::<Vec<_>>()) key=|r| r.clone() let:row>
                    <Row headline=row.1.name support=row.1.line>
                        <span class="bilanz-tempo">{row.1.pace.unwrap_or_else(|| "–".to_string())}</span>
                    </Row>
                </For>
            </ul>
            <More total=Signal::derive(move || rows.with(Vec::len)) shown=shown />
            <Show when=move || rows.with(Vec::is_empty)>
                <p class="body muted">{t().allgemein_nichts_gefunden()}</p>
            </Show>
        </section>
    }
}
