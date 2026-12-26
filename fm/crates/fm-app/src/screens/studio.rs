//! The Studio: the Aktion at a glance and its management. Gebiete (by Gruppe, how far each is), Läufe (under way and just ended), people and
//! their access. On a desktop it is a column beside the map; on a phone or tablet a page of its own.
use crate::{
    app::{
        actions,
        state::{Form, Place, StudioTab, Teil, Ui},
    },
    core::Core,
    map::layers::gruppe_color,
    model::{
        bilanz::lauf_began,
        overview::{self, Progress},
        search, words,
    },
    screens::{beitreten::can_join, bilanz::moment, nav::tab_name, people::People},
    text::t,
    ui::*,
};
use fm_domain::{Body, GebietId, GruppeId, GruppeIn, Lauf, LaufId, LaufStatus};
use leptos::prelude::*;

/// The list of the chosen section under its title: beside the map on a desktop, a page of its own on a phone or tablet (where the team page
/// holds people and access). The field under the title filters the list (U11); what the list makes new stands in the corner.
#[component]
pub fn Section(core: Core, ui: Ui) -> impl IntoView {
    let phone = Signal::derive(move || ui.form.get() == Form::Phone);
    let title = Signal::derive(move || tab_name(ui.studio_tab.get()));
    let invite = Signal::derive(move || {
        if crate::app::inviting::targets(core).is_empty() {
            return Vec::new();
        }
        vec![Act::new(IconName::Link, t().allgemein_einladen(), move || crate::screens::access::open(ui))]
    });
    let join = Signal::derive(move || {
        let open = move || ui.show(Place::Join);
        can_join(core).then(|| Act::new(IconName::Enter, t().beitreten_titel(), open)).into_iter().collect::<Vec<_>>()
    });
    let back = move || {
        ui.filter.set(String::new());
        ui.studio.set(false);
    };
    let field = move || {
        view! {
            <input
                type="search"
                placeholder=move || t().gebiete_durchsuchen(title.get())
                aria-label=move || t().gebiete_durchsuchen(title.get())
                prop:value=move || ui.filter.get()
                on:input=move |e| ui.filter.set(event_target_value(&e))
                on:keydown=move |e: leptos::ev::KeyboardEvent| {
                    if e.key() == "Escape" {
                        // the first Escape empties the field, the next one goes back to the map
                        if ui.filter.with_untracked(String::is_empty) && phone.get_untracked() {
                            back();
                        } else {
                            ui.filter.set(String::new());
                        }
                    }
                }
            />
            <Show when=move || !ui.filter.with(String::is_empty)>
                <IconButton icon=IconName::Close label=t().gebiete_filter_leeren() on_click=move |()| ui.filter.set(String::new()) />
            </Show>
        }
    };
    let filter = move || {
        view! {
            <div class="section-filter">
                <div class="searchbar small">
                    <Icon name=IconName::Search />
                    {field()}
                </div>
            </div>
        }
    };
    let list = move || match ui.studio_tab.get() {
        StudioTab::Gebiete => view! { <Gebiete core=core ui=ui /> }.into_any(),
        StudioTab::Laeufe => view! { <Laeufe core=core ui=ui /> <Acts acts=join /> }.into_any(),
        StudioTab::Personen => view! { <People core=core ui=ui /> <Acts acts=invite /> }.into_any(),
    };
    move || {
        if phone.get() {
            view! { <Page title=title on_back=move |()| back()>{filter()} {list}</Page> }.into_any()
        } else {
            view! {
                <header class="section-head">
                    <h2 class="headline grow">{move || title.get()}</h2>
                    <IconButton icon=IconName::Close label=t().gebiete_liste_schliessen() on_click=move |()| back() />
                </header>
                {filter()}
                <div class="studio-body">{list}</div>
            }
            .into_any()
        }
    }
}

/// Nothing in the list fits the words in its field.
#[component]
pub fn NoneFits() -> impl IntoView {
    view! { <p class="body muted search-none">{t().allgemein_nichts_gefunden()}</p> }
}

fn pick_gebiet(core: Core, ui: Ui, g: &GebietId) {
    actions::show_gebiet(core, ui, g);
    ui.enter(Place::Gebiet(g.clone()));
}

#[derive(Clone, PartialEq)]
struct Line {
    id: GebietId,
    name: String,
    houses: u32,
    progress: Progress,
}

#[component]
fn Gebiete(core: Core, ui: Ui) -> impl IntoView {
    let groups = Memo::new(move |_| {
        let q = ui.filter.get();
        let world = core.read(|i| i.device.world().clone()).unwrap_or_default();
        let mut heads: Vec<(Option<GruppeId>, String, u8)> = world
            .gruppen
            .values()
            .filter(|h| !h.deleted)
            .map(|h| (Some(h.value.id.clone()), t().navigation_gruppe_name(&h.value.name), h.value.color))
            .collect();
        heads.sort_by(|a, b| a.1.cmp(&b.1));
        heads.push((None, t().gebiete_ohne_gruppe(), 255));
        heads
            .into_iter()
            .map(|(gid, title, color)| {
                let mut lines: Vec<Line> = world
                    .gebiete
                    .values()
                    .filter(|h| !h.deleted && h.value.gruppe == gid && search::fits(&format!("{} {title}", h.value.name), &q))
                    .map(|h| {
                        let houses = overview::houses(&h.value);
                        let progress = core.peek(|i| overview::progress(&i.device, &h.value)).flatten().unwrap_or_default();
                        Line { id: h.value.id.clone(), name: h.value.name.clone(), houses, progress }
                    })
                    .collect();
                lines.sort_by(|a, b| a.name.cmp(&b.name));
                (gid, title, color, lines)
            })
            // a Gruppe shows also before it has a Gebiet (B8: a new one was nowhere to be seen); "Ohne Gruppe" only when it holds some
            .filter(|(gid, title, _, lines)| !lines.is_empty() || (gid.is_some() && search::fits(title, &q)))
            .map(|(gid, title, color, lines)| (title, color, lines, gid))
            .collect::<Vec<_>>()
    });
    let may = Memo::new(move |_| {
        core.read(|i| (crate::app::rights::may_draw(&i.device, crate::core::now()), crate::app::rights::may_run_aktion(&i.device, crate::core::now())))
            .unwrap_or((false, false))
    });
    let naming = RwSignal::new(false);
    let name = RwSignal::new(String::new());
    let color = RwSignal::new(0u8);
    let make = move || {
        let n = name.get_untracked().trim().to_string();
        let body = Body::Gruppe {
            gruppe: GruppeIn {
                id: GruppeId::new(crate::screens::forms::id_from(&n, crate::core::now())),
                name: n,
                color: color.get_untracked(),
                size: None,
                schalter: None,
                base_rev: 0,
            },
        };
        match core.check(&body) {
            Ok(()) => {
                core.act(body);
                naming.set(false);
                ui.note(t().gebiete_gruppe_angelegt());
            }
            Err(r) => ui.say(t().allgemein_geht_nicht(words::reason(&r))),
        }
    };
    let make = StoredValue::new(make);
    let acts = Signal::derive(move || {
        let (draw, group) = may.get();
        let mut acts = Vec::new();
        if group {
            acts.push(Act::new(IconName::Plus, t().gebiete_neue_gruppe(), move || {
                name.set(String::new());
                naming.set(true);
            }));
        }
        if draw {
            acts.push(Act::new(IconName::Pen, t().gebiete_zeichnen(), move || crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::NewGebiet)));
        }
        acts
    });
    view! {
        <Acts acts=acts />
        <Show when=move || groups.with(Vec::is_empty)>
            <Show when=move || ui.filter.with(String::is_empty) fallback=NoneFits>
                <Empty icon=IconName::MapPin title=t().gebiete_keins() text=t().gebiete_keins_weg() />
            </Show>
        </Show>
        // keyed by all it shows: a Gebiet whose houses arrive later (its ground is put together on the background thread) is drawn again
        <For each=move || groups.get() key=|g| (g.0.clone(), g.1, g.2.iter().map(|l| (l.id.clone(), l.name.clone(), l.houses, l.progress.percent())).collect::<Vec<_>>()) let:group>
            <div class="studio-group">
                {match group.3.clone() {
                    // a Gruppe opens its window (P2): name, colour, its Gebiete, delete
                    Some(gid) => view! {
                        <button type="button" class="list-heading row heading-btn state" on:click=move |_| ui.enter(Place::Gruppe(gid.clone(), Teil::Start))>
                            <span class="swatch" style=format!("background:{}", gruppe_color(group.1))></span>
                            <span class="grow">{group.0.clone()}</span>
                            <Icon name=IconName::Chevron />
                        </button>
                    }
                    .into_any(),
                    None => view! {
                        <h3 class="list-heading row">
                            <span class="swatch" style="background:var(--outline)"></span>
                            {group.0.clone()}
                        </h3>
                    }
                    .into_any(),
                }}
                <Show when={
                    let empty = group.2.is_empty();
                    move || empty
                }>
                    <p class="body muted studio-empty">{t().gebiete_keins()}</p>
                </Show>
                <ul class="list">
                    {group
                        .2
                        .into_iter()
                        .map(|line| {
                            let id = line.id.clone();
                            let on = Signal::derive({
                                let id = id.clone();
                                move || ui.working.get().as_ref() == Some(&id)
                            });
                            view! {
                                <Row headline=line.name.clone() support=t().gebiete_fertig(t().allgemein_haeuser(line.houses), line.progress.percent()) selected=on on_click=move |()| pick_gebiet(core, ui, &id)>
                                    <Ring value=line.progress.percent() meter=Meter::Done />
                                </Row>
                            }
                        })
                        .collect_view()}
                </ul>
            </div>
        </For>
        <Dialog
            open=naming
            title=t().gebiete_neue_gruppe()
            on_close=move |()| naming.set(false)
            body=move || view! {
                <TextField label=t().allgemein_name() value=name on_input=move |v| name.set(v) max=80u32 on_enter=move |()| make.with_value(|f| f()) />
                <crate::screens::gruppe::ColorChoice color=color />
            }
        >
            <Button label=t().allgemein_abbrechen() tone=Tone::Text on_click=move |()| naming.set(false) />
            <Button label=t().allgemein_anlegen() tone=Tone::Filled disabled=Signal::derive(move || name.with(|n| n.trim().is_empty())) on_click=move |()| make.with_value(|f| f()) />
        </Dialog>
    }
}

/// A Lauf as the list says it.
#[derive(Clone, PartialEq)]
struct Listed {
    active: bool,
    zurueck: bool,
    id: LaufId,
    name: String,
    when: String,
    houses: String,
    /// The person can come along: in this Gebiet.
    join: Option<GebietId>,
}

/// A Lauf opens its page (U12); one the person can come along in takes one tap for that (P6). The row stays the one it is while others mark in it
/// and its numbers change (a finger may be on its button).
fn lauf_row(core: Core, ui: Ui, l: Listed, now: Memo<Vec<Listed>>) -> impl IntoView {
    let (id, first) = (l.id.clone(), l.clone());
    let l = Memo::new(move |was: Option<&Listed>| now.with(|v| v.iter().find(|l| l.id == first.id).or(was).unwrap_or(&first).clone()));
    let say = move |what: fn(&Listed) -> &String| Signal::derive(move || l.with(|l| what(l).clone()));
    let (name, when, houses) = (say(|l| &l.name), say(|l| &l.when), say(|l| &l.houses));
    let open = {
        let id = id.clone();
        move |()| ui.enter(Place::Lauf(id.clone()))
    };
    if !l.with_untracked(|l| l.active) {
        let icon = if l.with_untracked(|l| l.zurueck) { IconName::Undo } else { IconName::Check };
        return view! { <Row headline=name support=when lead=Lead::Icon(icon) on_click=open>{move || houses.get()}</Row> }.into_any();
    }
    let join = Memo::new(move |_| l.with(|l| l.join.clone()));
    let trail = move || match join.get() {
        Some(gebiet) => {
            let id = id.clone();
            let along = move |()| actions::go_out(core, ui, &gebiet, Some(id.clone()));
            view! { <Button label=t().lauf_mitmachen() attr:aria-label=move || t().laeufe_mitmachen_in(name.get()) tone=Tone::Tonal on_click=along /> }
                .into_any()
        }
        None => view! { {move || houses.get()} }.into_any(),
    };
    view! {
        <li class="list-item two">
            <span class="live-dot" aria-hidden="true"></span>
            <button type="button" class="list-text state" on:click=move |_| open(())>
                <span class="list-headline">{move || name.get()}</span>
                <span class="list-support">{move || when.get()}</span>
            </button>
            <span class="list-trail">{trail}</span>
        </li>
    }
    .into_any()
}

#[component]
fn Laeufe(core: Core, ui: Ui) -> impl IntoView {
    let shown = RwSignal::new(ROWS);
    // how many there are, and what is said of those that are drawn (of a whole season only those are put into words)
    let runs = Memo::new(move |_| {
        let q = ui.filter.get();
        core.read(|i| {
            let world = i.device.world();
            let today = moment(crate::core::now());
            let of = |l: &Lauf| world.gebiet(&l.blatt.gebiet).map(|g| g.name.clone());
            let now = crate::core::now();
            let mut v: Vec<_> = world
                .laeufe
                .values()
                .filter_map(|l| {
                    of(l).filter(|gebiet| search::fits(&format!("{gebiet} {}", l.name.as_deref().unwrap_or_default()), &q)).map(|gebiet| (l, gebiet))
                })
                .collect();
            // under way first, and of those the ones the person can come along in
            v.sort_by_cached_key(|(l, _)| {
                let active = l.status == LaufStatus::Active;
                std::cmp::Reverse((active, active && i.device.may_join(&l.id, now), l.started_at))
            });
            let said = |(l, gebiet): (&Lauf, String)| {
                let active = l.status == LaufStatus::Active;
                let began = lauf_began(l.started_at, today, moment);
                let when = if active { t().laeufe_seit(began) } else { began };
                let join = (active && i.device.lauf() != Some(&l.id) && i.device.may_join(&l.id, now)).then(|| l.blatt.gebiet.clone());
                // (a number and its word stay on one line)
                let when = format!("{when} · {}", t().allgemein_personen(l.persons).replace(' ', "\u{a0}"));
                let (name, when) = match &l.name {
                    Some(name) => (name.clone(), format!("{gebiet} · {when}")),
                    None => (gebiet, when),
                };
                let houses = if l.zurueck.is_some() { t().laeufe_zurueck() } else { t().allgemein_haeuser(l.houses) };
                Listed { active, zurueck: l.zurueck.is_some(), id: l.id.clone(), name, when, houses, join }
            };
            (v.len(), v.into_iter().take(shown.get()).map(said).collect::<Vec<_>>())
        })
        .unwrap_or_default()
    });
    let part = move |active: bool, heading: String| {
        let these = Memo::new(move |_| runs.with(|r| r.1.iter().filter(|l| l.active == active).cloned().collect::<Vec<_>>()));
        let label = heading.clone();
        view! {
            <Show when=move || these.with(|v| !v.is_empty())>
                <h3 class="list-heading laeufe-heading">{heading.clone()}</h3>
            </Show>
            <ul class="list" class:laeufe-now=active aria-label=label>
                <For each=move || these.get() key=|l| (l.id.clone(), l.zurueck) let:lauf>{lauf_row(core, ui, lauf, these)}</For>
            </ul>
        }
    };
    view! {
        <Show when=move || runs.with(|r| r.0 == 0)>
            <Show when=move || ui.filter.with(String::is_empty) fallback=NoneFits>
                <Empty icon=IconName::Flag title=t().laeufe_keiner() text=t().laeufe_keiner_weg() />
            </Show>
        </Show>
        {part(true, t().laeufe_gerade())}
        {part(false, t().laeufe_beendet())}
        <More total=Signal::derive(move || runs.with(|r| r.0)) shown=shown />
    }
}
