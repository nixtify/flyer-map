//! What stands under the search bar: before anything is typed what was opened last and the frequent commands, then the best of what was found
//! and the rest kind by kind. A phone shows it as a page behind the bar, a desktop in a box under it; the arrow keys go through it.
use crate::{
    app::{
        actions,
        finding::{self, Finder},
        state::{Camera, Place, StudioTab, Ui},
    },
    core::Core,
    map::layers::gruppe_color,
    model::{
        overview::{self, Progress},
        search::{Cmd, Entry, Kind, Target},
    },
    screens::topbar::{open_studio, run_cmd},
    text::t,
    ui::*,
};
use fm_domain::BlattId;
use leptos::prelude::*;

/// Rows under one heading, and where the first of them stands among all.
#[derive(Clone, Debug, PartialEq)]
struct Section {
    /// None: the best one.
    heading: Option<String>,
    from: usize,
    rows: Vec<Entry>,
}

fn sections(finder: Finder, query: &str) -> Vec<Section> {
    let parts: Vec<(Option<String>, Vec<Entry>)> = if query.trim().is_empty() {
        vec![(Some(t().suche_zuletzt()), finder.recent()), (Some(t().suche_befehle()), finder.often())]
    } else {
        let found = finder.find(query);
        let others = found.others.into_iter().map(|(kind, rows)| (Some(kind_name(kind)), rows));
        std::iter::once((None, found.best.into_iter().collect())).chain(others).collect()
    };
    let mut from = 0;
    let filled = parts.into_iter().filter(|(_, rows)| !rows.is_empty());
    filled
        .map(|(heading, rows)| {
            let section = Section { heading, from, rows };
            from += section.rows.len();
            section
        })
        .collect()
}

fn kind_name(kind: Kind) -> String {
    match kind {
        Kind::Gruppe => t().suche_gruppen(),
        Kind::Gebiet => t().navigation_gebiete(),
        Kind::Lauf => t().navigation_laeufe(),
        Kind::Person => t().suche_personen(),
        Kind::House => t().suche_adressen(),
        Kind::Command => t().suche_befehle(),
    }
}

fn cmd_icon(cmd: Cmd) -> IconName {
    match cmd {
        Cmd::StartLauf | Cmd::Laeufe => IconName::Flag,
        Cmd::People => IconName::Link,
        Cmd::NewGebiet => IconName::Pen,
        Cmd::Settings => IconName::Settings,
        Cmd::Help => IconName::Help,
        Cmd::Gebiete => IconName::MapPin,
        Cmd::Team => IconName::Users,
        Cmd::Dark => IconName::Moon,
        Cmd::Light => IconName::Sun,
        Cmd::ShowAll => IconName::Fit,
        Cmd::Leave => IconName::Exit,
    }
}

/// What stands in front of a hit: how far a Gebiet is, the colour of a Gruppe, the letters of a person, else a symbol.
fn front(core: Core, entry: &Entry) -> AnyView {
    let icon = |name| view! { <span class="list-lead"><Icon name=name /></span> }.into_any();
    match &entry.target {
        Target::Gruppe(g) => {
            let color = core.read(|i| i.device.world().gruppe(g).map(|x| x.color)).flatten().unwrap_or_default();
            view! { <span class="list-lead"><span class="swatch" style=format!("background:{}", gruppe_color(color))></span></span> }.into_any()
        }
        Target::Gebiet(g) => {
            let g = g.clone();
            let done = Signal::derive(move || {
                core.read(|i| {
                    let houses = i.device.world().gebiet(&g).map_or(0, overview::houses);
                    Progress::of(&i.device.tally(&BlattId::own(&g)), houses).percent()
                })
                .unwrap_or_default()
            });
            view! { <Ring value=done meter=Meter::Done /> }.into_any()
        }
        Target::Person(_) => view! { <Avatar name=entry.title.clone() /> }.into_any(),
        Target::Lauf(_) => icon(IconName::Flag),
        Target::House(..) => icon(IconName::House),
        Target::Cmd(cmd) => icon(cmd_icon(*cmd)),
    }
}

/// Go to what was found. The search closes; its place on the way back is the map.
fn go(core: Core, ui: Ui, entry: Entry) {
    ui.searching.set(false);
    match entry.target {
        Target::Gruppe(g) => ui.show(Place::Gruppe(g)),
        Target::Gebiet(g) => {
            actions::show_gebiet(core, ui, &g);
            ui.show(Place::Gebiet(g));
        }
        Target::Lauf(l) => ui.show(Place::Lauf(l)),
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
        // the team, with this person in its field
        Target::Person(p) => {
            finding::remember(core, Target::Person(p));
            ui.close();
            open_studio(ui, StudioTab::Personen);
            ui.filter.set(entry.title);
        }
        Target::Cmd(cmd) => run_cmd(core, ui, cmd),
    }
}

/// The hits and which of them the arrow keys stand on.
#[derive(Clone, Copy)]
pub struct Hits {
    core: Core,
    ui: Ui,
    finder: Finder,
    sections: Memo<Vec<Section>>,
    chosen: RwSignal<Option<usize>>,
}

impl Hits {
    pub fn new(core: Core, ui: Ui) -> Hits {
        let finder = Finder::new(core, ui);
        let sections = Memo::new(move |_| if ui.searching.get() { ui.search.with(|q| sections(finder, q)) } else { Vec::new() });
        let chosen = RwSignal::new(None);
        // other words, another choice
        Effect::new(move |_| {
            ui.search.track();
            ui.searching.track();
            chosen.set(None);
        });
        Hits { core, ui, finder, sections, chosen }
    }

    fn nothing(self) -> bool {
        self.sections.with(Vec::is_empty) && self.ui.search.with(|q| !q.trim().is_empty())
    }

    /// The one that Enter takes: the chosen one, else the best.
    fn at(self) -> Option<usize> {
        self.chosen.get_untracked().or_else(|| self.sections.with_untracked(|s| s.first().is_some_and(|s| s.heading.is_none())).then_some(0))
    }

    /// The arrow keys: one further or back, starting at the best one, and no further than the ends.
    pub fn step(self, down: bool) {
        let last = self.sections.with_untracked(|s| s.last().map(|s| s.from + s.rows.len() - 1));
        let Some(last) = last else { return };
        let to = match (self.at(), down) {
            (None, true) => 0,
            (None, false) => last,
            (Some(n), true) => (n + 1).min(last),
            (Some(n), false) => n.saturating_sub(1),
        };
        self.chosen.set(Some(to));
        if let Some(row) = document().get_element_by_id(&row_id(to)) {
            let how = web_sys::ScrollIntoViewOptions::new();
            how.set_block(web_sys::ScrollLogicalPosition::Nearest);
            row.scroll_into_view_with_scroll_into_view_options(&how);
        }
    }

    pub fn enter(self) {
        let row = self.at().and_then(|n| self.sections.with_untracked(|s| s.iter().flat_map(|s| &s.rows).nth(n).cloned()));
        if let Some(entry) = row {
            go(self.core, self.ui, entry);
        }
    }

    /// The row the arrow keys stand on, for the field (`aria-activedescendant`).
    pub fn chosen_id(self) -> Option<String> {
        self.chosen.get().map(row_id)
    }
}

fn row_id(n: usize) -> String {
    format!("treffer-{n}")
}

#[component]
pub fn Suche(hits: Hits) -> impl IntoView {
    let Hits { core, ui, sections, chosen, finder } = hits;
    let row = move |n: usize, entry: Entry| {
        let selected = Signal::derive(move || chosen.get() == Some(n));
        let (front, title) = (front(core, &entry), entry.title.clone());
        let sub = entry.sub.clone();
        let click = move |()| go(core, ui, entry.clone());
        if sub.is_empty() {
            view! { <Row id=row_id(n) front=front headline=title selected=selected on_click=click /> }.into_any()
        } else {
            view! { <Row id=row_id(n) front=front headline=title support=sub selected=selected on_click=click /> }.into_any()
        }
    };
    view! {
        <div class="hits" id="treffer" role="region" aria-label=t().suche_treffer()>
            {move || {
                sections
                    .get()
                    .into_iter()
                    .map(|s| {
                        let class = if s.heading.is_none() { "list best" } else { "list" };
                        let label = s.heading.clone();
                        view! {
                            <section>
                                {s.heading.map(|h| view! { <h3 class="list-heading">{h}</h3> })}
                                <ul class=class aria-label=label>{s.rows.into_iter().enumerate().map(|(n, e)| row(s.from + n, e)).collect_view()}</ul>
                            </section>
                        }
                    })
                    .collect_view()
            }}
            <p class="body muted search-none" role="status" hidden=move || !hits.nothing()>
                {move || if finder.coming() { t().allgemein_laedt() } else { t().allgemein_nichts_gefunden() }}
            </p>
        </div>
    }
}
