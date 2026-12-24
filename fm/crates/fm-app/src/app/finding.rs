//! What the search looks through (`crate::model::search`), put together from what the device holds. The device only holds what its person may
//! see: the server cuts the world and the list of people to them.
use super::state::{Place, Ui};
use crate::{
    core::{Core, Ground, Server},
    model::{
        overview,
        search::{natural, recent, Cmd, Entry, Kind, Shared, Target},
        words,
    },
    text::t,
};
use fm_domain::{Action, Art, GebietId, LaufStatus};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
};

/// So many Gebiete are opened on the background thread at the same time for the search.
const AT_ONCE: usize = 4;

/// The Gebiete the person may start a Lauf in, by name.
pub fn may_start_in(core: Core) -> Vec<GebietId> {
    let now = crate::core::now();
    let mut all: Vec<(String, GebietId)> = core
        .read(|i| {
            let gebiete = i.device.world().gebiete.values().filter(|h| !h.deleted).map(|h| &h.value);
            gebiete.filter(|g| g.art == Art::Austeilen && i.device.may(Action::StartRun, &g.id, now)).map(|g| (g.name.clone(), g.id.clone())).collect()
        })
        .unwrap_or_default();
    all.sort_by(|a, b| natural(&a.0, &b.0));
    all.into_iter().map(|(_, id)| id).collect()
}

/// What the person can tell the app to do.
fn commands(core: Core) -> Vec<Entry> {
    let now = crate::core::now();
    let (draw, manage) =
        core.read(|i| (crate::app::rights::may_draw(&i.device, now), crate::app::rights::may_manage_people(&i.device, now))).unwrap_or_default();
    let start = !may_start_in(core).is_empty();
    let t = t();
    [
        (Cmd::StartLauf, start, t.suche_lauf_starten(), t.suche_lauf_starten_auch()),
        (Cmd::People, manage, t.allgemein_einladen(), t.suche_einladen_auch()),
        (Cmd::NewGebiet, draw, t.suche_neues_gebiet(), t.suche_neues_gebiet_auch()),
        (Cmd::Settings, true, t.navigation_einstellungen(), t.suche_einstellungen_auch()),
        (Cmd::Help, true, t.navigation_hilfe(), t.suche_hilfe_auch()),
        (Cmd::Gebiete, true, t.navigation_gebiete(), t.suche_gebiete_auch()),
        (Cmd::Laeufe, true, t.navigation_laeufe(), t.suche_laeufe_auch()),
        (Cmd::Team, true, t.navigation_team(), t.suche_team_auch()),
        (Cmd::Dark, true, t.suche_dunkel(), t.suche_dunkel_auch()),
        (Cmd::Light, true, t.suche_hell(), t.suche_hell_auch()),
        (Cmd::ShowAll, true, t.karte_alle_gebiete(), t.suche_alle_gebiete_auch()),
        (Cmd::Leave, true, t.suche_verlassen(), t.suche_verlassen_auch()),
    ]
    .into_iter()
    .filter(|(_, may, ..)| *may)
    .map(|(cmd, _, title, also)| Entry::new(Kind::Command, title, "", Target::Cmd(cmd)).also(also))
    .collect()
}

/// Everything but the addresses: a few hundred things, put together again when something changed.
fn small(core: Core) -> Vec<Entry> {
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    let mut out = commands(core);
    out.extend(
        core.read(|i| {
            let world = i.device.world();
            let mut out = Vec::new();
            for g in world.gruppen.values().filter(|h| !h.deleted).map(|h| &h.value) {
                let gebiete = world.gebiete.values().filter(|h| !h.deleted && h.value.gruppe.as_ref() == Some(&g.id)).count();
                let gruppe = Entry::new(Kind::Gruppe, g.name.clone(), t().suche_gruppe_mit(gebiete as u32), Target::Gruppe(g.id.clone()));
                out.push(gruppe.also(t().navigation_gruppe()));
            }
            for g in world.gebiete.values().filter(|h| !h.deleted).map(|h| &h.value) {
                out.push(Entry::new(Kind::Gebiet, g.name.clone(), overview::gebiet_line(world, g, overview::houses(g)), Target::Gebiet(g.id.clone())));
            }
            // under way first, then the latest
            let mut laeufe: Vec<_> = world.laeufe.values().collect();
            laeufe.sort_by_key(|l| (l.status != LaufStatus::Active, std::cmp::Reverse(l.started_at)));
            for l in laeufe {
                let Some(g) = world.gebiet(&l.blatt.gebiet) else { continue };
                let when = l.ended_at.map_or_else(|| t().laeufe_seit(overview::clock(l.started_at, offset)), |_| overview::date(l.started_at, offset));
                let sub = format!("{when} · {} · {}", t().allgemein_haeuser(l.houses), t().allgemein_personen(l.persons));
                out.push(Entry::new(Kind::Lauf, t().navigation_lauf_in(&g.name), sub, Target::Lauf(l.id.clone())));
            }
            out
        })
        .unwrap_or_default(),
    );
    for p in core.people(PeopleAsk::List).map(|l| l.people).unwrap_or_default() {
        let role = p.grants.iter().map(|g| g.role).min().map_or_else(|| t().suche_person(), |r| words::role(r).to_string());
        out.push(Entry::new(Kind::Person, p.name, role, Target::Person(p.principal)));
    }
    out
}

/// The addresses of one Gebiet. A street may hold many houses without a number: one of them stands for all.
fn addresses(gebiet: &GebietId, name: &str, ground: &Ground) -> Vec<Entry> {
    let mut plain = HashSet::new();
    let field = &ground.field;
    let mut out = Vec::with_capacity(field.houses.len());
    for house in &field.houses {
        let address = field.address(house);
        if !house.number.is_empty() || plain.insert(address.clone()) {
            out.push(Entry::new(Kind::House, address, name, Target::House(gebiet.clone(), house.key.clone())));
        }
    }
    out
}

/// The addresses of every Gebiet whose houses are here, and whether more are on their way.
#[derive(Clone, Debug, Default, PartialEq)]
struct Addresses {
    parts: Vec<Shared>,
    coming: bool,
}

/// What was put together of a Gebiet: the houses and the name it was made from.
type Made = (Weak<Ground>, String, Shared);

/// The things to find, kept up to date while the search is open.
#[derive(Clone, Copy)]
pub struct Finder {
    core: Core,
    ui: Ui,
    small: Memo<Shared>,
    addresses: Memo<Addresses>,
}

impl Finder {
    pub fn new(core: Core, ui: Ui) -> Finder {
        // two steps: the words are only gone through again when an entry is another one, not with every mark somebody sets
        let entries = Memo::new(move |_| if ui.searching.get() { small(core) } else { Vec::new() });
        let small = Memo::new(move |_| Shared::new(entries.get()));
        // the addresses of a Gebiet are put together once, and again only for other houses or another name
        let made = StoredValue::new_local(HashMap::<GebietId, Made>::new());
        let addresses = Memo::new(move |_| {
            if !ui.searching.get() {
                return Addresses::default();
            }
            let gebiete: Vec<(GebietId, String)> = core
                .read(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).map(|h| (h.value.id.clone(), h.value.name.clone())).collect())
                .unwrap_or_default();
            // in a city a hundred Gebiete are not opened yet: a few at a time, each brings the next, so the field answers from the first tap on
            let there: Vec<_> = gebiete
                .into_iter()
                .filter_map(|(id, name)| {
                    let free = core.peek(|i| i.grounds_held().1 < AT_ONCE).unwrap_or(false);
                    let ground = if free { core.ground(&id) } else { core.ground_held(&id) };
                    ground.map(|ground| (id, name, ground))
                })
                .collect();
            let parts = made
                .try_update_value(|made| {
                    let mut kept = std::mem::take(made);
                    let mut parts = Vec::with_capacity(there.len());
                    for (id, name, ground) in there {
                        let part = match kept.remove(&id) {
                            Some((of, called, part)) if called == name && std::ptr::eq(of.as_ptr(), Rc::as_ptr(&ground)) => part,
                            _ => Shared::new(addresses(&id, &name, &ground)),
                        };
                        parts.push(part.clone());
                        made.insert(id, (Rc::downgrade(&ground), name, part));
                    }
                    parts
                })
                .unwrap_or_default();
            let coming = core.peek(|i| i.grounds_held().1 > 0 || matches!(&i.server, Server::Remote(r) if !r.loading.is_empty())).unwrap_or(false);
            Addresses { parts, coming }
        });
        Finder { core, ui, small, addresses }
    }

    /// Addresses are still being loaded: what is not found may yet come.
    pub fn coming(self) -> bool {
        self.addresses.with(|a| a.coming)
    }

    pub fn find(self, query: &str) -> crate::model::search::Found {
        self.small.with(|small| self.addresses.with(|a| crate::model::search::find(std::iter::once(&**small).chain(a.parts.iter().map(|p| &**p)), query)))
    }

    /// The commands offered before anything is typed.
    pub fn often(self) -> Vec<Entry> {
        self.small.with(|small| Cmd::OFTEN.iter().filter_map(|c| small.entries().iter().find(|e| e.target == Target::Cmd(*c)).cloned()).collect())
    }

    /// What was opened last on this device and is still there for the person to see.
    pub fn recent(self) -> Vec<Entry> {
        self.ui.searching.track();
        recent::read(&kept(self.core).map(|(_, list)| list).unwrap_or_default()).into_iter().filter_map(|target| self.entry(target)).collect()
    }

    fn entry(self, target: Target) -> Option<Entry> {
        let Target::House(gebiet, key) = &target else {
            return self.small.with(|small| small.entries().iter().find(|e| e.target == target).cloned());
        };
        let name = self.core.read(|i| i.device.world().gebiet(gebiet).map(|g| g.name.clone())).flatten()?;
        let ground = self.core.ground(gebiet)?;
        let address = ground.field.houses.iter().find(|h| h.key == *key).map(|h| ground.field.address(h))?;
        Some(Entry::new(Kind::House, address, name, target))
    }
}

/// Where the last opened of this person in this Aktion are kept, and what is kept there. (Signing out clears it, `core::store::forget`.)
fn kept(core: Core) -> Option<(String, String)> {
    let key = core.peek(|i| format!("fm7/recent/{}/{}", i.device.me().principal, i.device.aktion().aktion))?;
    let list = crate::platform::kept(&key).unwrap_or_default();
    Some((key, list))
}

/// Remember that this was opened.
pub fn remember(core: Core, target: Target) {
    if let Some((key, list)) = kept(core) {
        crate::platform::keep(&key, &recent::opened(&list, target));
    }
}

/// Remember every thing that opens, wherever it was opened from.
pub fn remember_places(core: Core, ui: Ui) {
    Effect::new(move |_| {
        let target = ui.place.with(|p| match p {
            Some(Place::Gruppe(g)) => Some(Target::Gruppe(g.clone())),
            Some(Place::Gebiet(g)) => Some(Target::Gebiet(g.clone())),
            Some(Place::Lauf(l)) => Some(Target::Lauf(l.clone())),
            Some(Place::House(g, key)) => Some(Target::House(g.clone(), key.clone())),
            _ => None,
        });
        if let Some(target) = target {
            remember(core, target);
        }
    });
}
