//! The top of the screen: the search bar, which is also where commands are given and, on a phone or tablet, the way to every place (the
//! start panel under it, FEATURES.md N1), with who is out now.
use crate::{
    app::{
        actions,
        state::{Camera, Form, Place, StudioTab, Ui},
    },
    core::Core,
    model::{
        overview,
        search::{self, Cmd, Entry, Kind, Target},
    },
    screens::{
        live::{self, LiveDot, LiveStrip},
        startfeld::Startfeld,
    },
    text::t,
    ui::*,
};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;

fn entries(core: Core) -> Vec<Entry> {
    let now = crate::core::now();
    let mut out = Vec::new();
    let world_and_more = core.read(|i| {
        let world = i.device.world().clone();
        let draw = crate::app::rights::may_draw(&i.device, now);
        let manage = crate::app::rights::may_manage_people(&i.device, now);
        let progress = crate::app::rights::may_see_progress(&i.device, now);
        (world, draw, manage, progress)
    });
    let Some((world, draw, manage, progress)) = world_and_more else { return out };
    let t = t();
    let cmd = |title: String, also: String, c: Cmd| Entry::new(Kind::Command, title, "", Target::Cmd(c)).also(&also);
    if draw {
        out.push(cmd(t.suche_neues_gebiet(), t.suche_neues_gebiet_auch(), Cmd::NewGebiet));
    }
    out.push(cmd(t.navigation_gebiete(), t.suche_gebiete_auch(), Cmd::Studio));
    if progress {
        out.push(cmd(t.bilanz_fortschritt(), t.bilanz_suchwoerter(), Cmd::Progress));
    }
    if manage {
        out.push(cmd(t.allgemein_einladen(), t.suche_einladen_auch(), Cmd::People));
    }
    out.push(cmd(t.navigation_einstellungen(), t.suche_einstellungen_auch(), Cmd::Settings));
    out.push(cmd(t.navigation_hilfe(), t.suche_hilfe_auch(), Cmd::Help));
    out.push(cmd(t.suche_dunkel(), t.suche_dunkel_auch(), Cmd::Dark));
    out.push(cmd(t.suche_hell(), t.suche_hell_auch(), Cmd::Light));
    out.push(cmd(t.karte_alle_gebiete(), t.suche_alle_gebiete_auch(), Cmd::ShowAll));
    out.push(cmd(t.suche_verlassen(), t.suche_verlassen_auch(), Cmd::Leave));
    for h in world.gebiete.values().filter(|h| !h.deleted) {
        let g = &h.value;
        let houses = core.ground(&g.id).map_or(0, |gr| gr.field.houses.len() as u32);
        out.push(Entry::new(Kind::Gebiet, g.name.clone(), overview::gebiet_line(&world, g, houses), Target::Gebiet(g.id.clone())));
        if let Some(ground) = core.ground(&g.id) {
            for house in &ground.field.houses {
                // the shown address names only the first few; the house is found by each
                let more: Vec<String> = house.more.iter().map(|a| format!("{} {}", a.street.as_deref().unwrap_or_default(), a.number)).collect();
                let found = Entry::new(Kind::Street, ground.field.address(house), g.name.clone(), Target::House(g.id.clone(), house.key.clone()));
                out.push(found.also(&more.join(" ")));
            }
        }
    }
    for l in overview::running(&world) {
        if let Some(g) = world.gebiet(&l.blatt.gebiet) {
            out.push(Entry::new(
                Kind::Lauf,
                t.navigation_lauf_in(&g.name),
                format!("{} · {}", t.allgemein_haeuser(l.houses), t.allgemein_personen(l.persons)),
                Target::Lauf(l.blatt.gebiet.clone()),
            ));
        }
    }
    if let Ok(list) = core.people(PeopleAsk::List) {
        for p in list.people {
            out.push(Entry::new(Kind::Person, p.name, t.suche_person(), Target::Person(p.principal)));
        }
    }
    out
}

fn kind_icon(kind: Kind) -> IconName {
    match kind {
        Kind::Command => IconName::Chevron,
        Kind::Gebiet => IconName::MapPin,
        Kind::Lauf => IconName::Flag,
        Kind::Street => IconName::House,
        Kind::Person => IconName::Users,
    }
}

pub fn run_cmd(core: Core, ui: Ui, cmd: Cmd) {
    match cmd {
        Cmd::NewGebiet => {
            actions::stop_working(core, ui);
            ui.choosing.set(false);
            ui.close();
            ui.drawing.set(Some(Vec::new()));
        }
        Cmd::Studio => open_studio(ui, StudioTab::Gebiete),
        Cmd::People => {
            open_studio(ui, StudioTab::Personen);
            crate::screens::access::open(ui);
        }
        Cmd::Progress => ui.show(Place::Fortschritt),
        Cmd::Settings => ui.show(Place::Settings),
        Cmd::Help => ui.show(Place::Help),
        Cmd::Dark => ui.theme.set(Theme::Dark),
        Cmd::Light => ui.theme.set(Theme::Light),
        Cmd::ShowAll => {
            let rings: Vec<[f64; 2]> =
                core.peek(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
            let b = fm_field::geo::Bounds::of(&rings);
            if !b.is_empty() {
                ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
            }
        }
        Cmd::Leave => {
            ui.close();
            actions::stop_working(core, ui);
            core.stop();
        }
    }
}

pub fn open_studio(ui: Ui, tab: StudioTab) {
    ui.filter.set(String::new());
    ui.studio_tab.set(tab);
    ui.studio.set(true);
}

fn pick(core: Core, ui: Ui, target: Target) {
    ui.searching.set(false);
    ui.search.set(String::new());
    match target {
        Target::Gebiet(g) | Target::Lauf(g) => {
            actions::show_gebiet(core, ui, &g);
            ui.show(Place::Gebiet(g));
        }
        Target::House(g, key) => {
            if ui.working.get_untracked().as_ref() != Some(&g) {
                actions::work_in(core, ui, &g);
            }
            if let Some(at) = core.ground(&g).and_then(|gr| gr.field.houses.iter().find(|h| h.key == key).map(|h| h.at)) {
                let d = 0.0006;
                ui.camera.set(Some(Camera::Fit([at[0] - d, at[1] - d, at[0] + d, at[1] + d])));
            }
            ui.selected.set(Some(key.clone()));
            ui.show(Place::House(g, key));
        }
        Target::Person(_) => open_studio(ui, StudioTab::Personen),
        Target::Cmd(cmd) => run_cmd(core, ui, cmd),
    }
}

#[component]
pub fn TopBar(core: Core, ui: Ui) -> impl IntoView {
    let phone = Signal::derive(move || ui.form.get() == Form::Phone);
    let all = Memo::new(move |_| if ui.searching.get() { entries(core) } else { Vec::new() });
    let found = Memo::new(move |_| {
        let q = ui.search.get();
        all.with(|all| {
            if q.trim().is_empty() {
                all.iter().filter(|e| e.kind == Kind::Command).take(6).cloned().collect::<Vec<_>>()
            } else {
                search::find(all, &q, 8).into_iter().cloned().collect()
            }
        })
    });
    // a phone or tablet shows the start panel under the empty bar (FEATURES.md N1); typing makes it the search
    let start = Signal::derive(move || phone.get() && ui.search.with(|q| q.trim().is_empty()));
    let runs = live::runs(core);
    let me = Memo::new(move |_| core.read(|i| i.device.me().principal.clone()).unwrap_or_default());
    let my_name = Memo::new(move |_| {
        let me = me.get();
        core.people(PeopleAsk::List).ok().and_then(|p| p.people.into_iter().find(|x| x.principal == me).map(|x| x.name)).unwrap_or_default()
    });
    let shut = move || {
        ui.searching.set(false);
        ui.search.set(String::new());
    };
    view! {
        <div class="top" class:unfolded=move || ui.searching.get() && start.get()>
            <div class="searchbar" class:open=move || ui.searching.get()>
                <Icon name=IconName::Search />
                <input
                    type="search"
                    placeholder=t().suche_feld()
                    aria-label=t().suche_feld()
                    prop:value=move || ui.search.get()
                    on:focus=move |_| ui.searching.set(true)
                    on:click=move |_| ui.searching.set(true)
                    on:input=move |e| {
                        ui.searching.set(true);
                        ui.search.set(event_target_value(&e))
                    }
                    on:keydown=move |e: leptos::ev::KeyboardEvent| match e.key().as_str() {
                        "Enter" => {
                            if let Some(first) = found.with_untracked(|f| f.first().cloned()) {
                                pick(core, ui, first.target)
                            }
                        }
                        "Escape" => shut(),
                        _ => {}
                    }
                />
                <Show
                    when=move || ui.searching.get()
                    fallback=move || {
                        view! {
                            <Show when=move || phone.get()>
                                <LiveDot ui=ui runs=runs />
                            </Show>
                            <button type="button" class="avatar-btn state" aria-label=t().navigation_konto() title=t().navigation_konto() on:click=move |_| ui.show(Place::Settings)>
                                <Avatar name=my_name />
                            </button>
                        }
                    }
                >
                    <IconButton icon=IconName::Close label=t().suche_schliessen() on_click=move |()| shut() />
                </Show>
            </div>
            <Show when=move || !ui.searching.get()>
                <crate::screens::making::MapStatus core=core ui=ui />
            </Show>
            <Show when=move || ui.searching.get()>
                <Show
                    when=move || start.get()
                    fallback=move || {
                        view! {
                            <div class="search-results">
                                <Show when=move || found.with(Vec::is_empty) && !ui.search.with(String::is_empty)>
                                    <p class="body muted search-none">{t().allgemein_nichts_gefunden()}</p>
                                </Show>
                                <ul class="list">
                                    <For each=move || found.get() key=|e| format!("{:?}{}", e.target, e.title) let:entry>
                                        {
                                            let target = entry.target.clone();
                                            view! {
                                                <Row headline=entry.title.clone() support=entry.sub.clone() lead=Lead::Icon(kind_icon(entry.kind)) on_click=move |()| pick(core, ui, target.clone()) />
                                            }
                                        }
                                    </For>
                                </ul>
                            </div>
                        }
                    }
                >
                    <Startfeld core=core ui=ui runs=runs />
                </Show>
            </Show>
            <LiveStrip core=core ui=ui runs=runs />
        </div>
    }
}
