//! The top of the screen: the search bar, which is also where commands are given and, on a phone or tablet, the way to every place (the
//! start panel under it, FEATURES.md N1), with who is out now.
use crate::{
    app::{
        actions,
        state::{Camera, Form, Place, StudioTab, Ui},
    },
    core::Core,
    model::search::{Cmd, Kind, Target},
    screens::{
        finding::Finder,
        live::{self, LiveDot, LiveStrip},
        startfeld::Startfeld,
    },
    text::t,
    ui::*,
};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;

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
            ui.to_map();
            ui.drawing.set(Some(Vec::new()));
        }
        Cmd::Studio => open_studio(ui, StudioTab::Gebiete),
        Cmd::People => {
            open_studio(ui, StudioTab::Personen);
            crate::screens::access::open(ui);
        }
        Cmd::Join => ui.enter(Place::Join),
        Cmd::Progress => ui.enter(Place::Fortschritt),
        Cmd::Settings => ui.enter(Place::Settings),
        Cmd::Report => ui.enter(Place::MeldenBereich),
        Cmd::Help => ui.enter(Place::Help),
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
        Cmd::Leave => actions::leave(core, ui),
    }
}

pub fn open_studio(ui: Ui, tab: StudioTab) {
    ui.filter.set(String::new());
    ui.studio_tab.set(tab);
    ui.studio.set(true);
    if !untrack(|| ui.list_shown()) {
        // the feed stands in its place
        ui.close();
    }
}

fn pick(core: Core, ui: Ui, target: Target) {
    ui.searching.set(false);
    ui.search.set(String::new());
    match target {
        Target::Gebiet(g) | Target::Lauf(g) => {
            actions::show_gebiet(core, ui, &g);
            ui.enter(Place::Gebiet(g));
        }
        Target::House(g, key) => {
            if ui.working.get_untracked().as_ref() != Some(&g) {
                actions::work_in(core, ui, &g);
            }
            if let Some(at) = core.ground(&g).and_then(|gr| gr.field.houses.iter().find(|h| h.key == key).map(|h| h.at)) {
                let d = 0.0006;
                ui.camera.set(Some(Camera::Fit([at[0] - d, at[1] - d, at[0] + d, at[1] + d])));
            }
            ui.enter(Place::House(g, key));
        }
        Target::Person(_) => open_studio(ui, StudioTab::Personen),
        Target::Cmd(cmd) => run_cmd(core, ui, cmd),
    }
}

#[component]
pub fn TopBar(core: Core, ui: Ui) -> impl IntoView {
    let phone = Signal::derive(move || ui.form.get() == Form::Phone);
    let finder = Finder::new(core, ui);
    let found = finder.found;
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
                            <button type="button" class="avatar-btn state" aria-label=t().navigation_konto() title=t().navigation_konto() on:click=move |_| ui.enter(Place::Settings)>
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
                                    <p class="body muted search-none">
                                        {move || if finder.missing.get() { t().suche_adressen_fehlen() } else { t().allgemein_nichts_gefunden() }}
                                    </p>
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
