//! What the search bar finds: commands, Gruppen, Gebiete, Läufe and people as they are now, and the addresses of every Gebiet the person sees.
//! The maps of the Gebiete are loaded when the search needs them, not before, and each is read into the addresses once. The device only holds
//! what its person may see. Before anything is typed there is what was opened last, and the frequent commands.
use crate::{
    app::{
        rights,
        state::{Place, Ui},
    },
    core::{Core, Ground},
    model::{
        addresses::{Addresses, Hit},
        overview,
        search::{self, recent, Cmd, Entry, Fitness, Found, Kind, Known, Target, PER_KIND},
        words,
    },
    screens::beitreten::can_join,
    text::t,
};
use fm_domain::{GebietId, LaufStatus};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;
use std::rc::{Rc, Weak};

/// A Gebiet with its houses as they were read: a new map is another `Ground`. The search does not keep a map that nothing else needs.
#[derive(Clone)]
struct Held(GebietId, Weak<Ground>);

impl PartialEq for Held {
    fn eq(&self, other: &Held) -> bool {
        self.0 == other.0 && Weak::ptr_eq(&self.1, &other.1)
    }
}

/// What the person can tell the app to do.
fn commands(core: Core) -> Vec<Entry> {
    let now = crate::core::now();
    let start = !super::marker::startable(core).is_empty();
    let join = can_join(core);
    let report = super::meldung::can_report(core);
    let t = t();
    core.read(|i| {
        let d = &i.device;
        [
            (Cmd::StartLauf, start, t.marker_lauf_starten(), t.suche_lauf_starten_auch()),
            (Cmd::People, rights::may_manage_people(d, now), t.allgemein_einladen(), t.suche_einladen_auch()),
            (Cmd::NewGebiet, rights::may_draw(d, now), t.suche_neues_gebiet(), t.suche_neues_gebiet_auch()),
            (Cmd::Join, join, t.beitreten_titel(), t.suche_beitreten_auch()),
            (Cmd::Settings, true, t.navigation_einstellungen(), t.suche_einstellungen_auch()),
            (Cmd::Help, true, t.navigation_hilfe(), t.suche_hilfe_auch()),
            (Cmd::Report, report, t.meldung_melden(), t.hilfe_melden_auch()),
            (Cmd::Idea, report, t.meldung_idee_einreichen(), t.meldung_idee_auch()),
            (Cmd::Gebiete, true, t.navigation_gebiete(), t.suche_gebiete_auch()),
            (Cmd::Laeufe, true, t.navigation_laeufe(), t.suche_laeufe_auch()),
            (Cmd::Team, rights::in_a_team(d, now), t.navigation_team(), t.suche_team_auch()),
            (Cmd::Progress, rights::may_see_progress(d, now), t.bilanz_fortschritt(), t.bilanz_suchwoerter()),
            (Cmd::Dark, true, t.suche_dunkel(), t.suche_dunkel_auch()),
            (Cmd::Light, true, t.suche_hell(), t.suche_hell_auch()),
            (Cmd::ShowAll, true, t.karte_alle_gebiete(), t.suche_alle_gebiete_auch()),
            (Cmd::Leave, true, t.suche_verlassen(), t.suche_verlassen_auch()),
        ]
    })
    .into_iter()
    .flatten()
    .filter(|(_, may, ..)| *may)
    .map(|(cmd, _, title, also)| Entry::new(Kind::Command, title, "", Target::Cmd(cmd)).also(also))
    .collect()
}

/// Everything but the addresses.
fn entries(core: Core) -> Vec<Entry> {
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    let mut out = commands(core);
    core.read(|i| {
        let world = i.device.world();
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
            let since = l.status == LaufStatus::Active;
            let when = if since { t().laeufe_seit(overview::clock(l.started_at, offset)) } else { overview::date(l.started_at, offset) };
            let sub = format!("{when} · {} · {}", t().allgemein_haeuser(l.houses), t().allgemein_personen(l.persons));
            out.push(Entry::new(Kind::Lauf, t().navigation_lauf_in(&g.name), sub, Target::Lauf(l.id.clone())));
        }
    });
    for p in core.people(PeopleAsk::List).map(|l| l.people).unwrap_or_default() {
        let role = overview::strongest(p.grants.iter().map(|g| g.role)).map_or_else(|| t().suche_person(), |r| words::role(r).to_string());
        out.push(Entry::new(Kind::Person, p.name, role, Target::Person(p.principal)));
    }
    out
}

/// Bring the addresses up to what is there now: whether they changed, and whether the map of a Gebiet is missing.
fn hold(core: Core, addresses: &mut Addresses<Held>) -> (bool, bool) {
    let world = core.read(|i| i.device.world().clone());
    let mut missing = false;
    let mut there = Vec::new();
    for g in world.iter().flat_map(|w| w.gebiete.values()).filter(|h| !h.deleted).map(|h| &h.value) {
        match core.ground(&g.id) {
            Some(ground) => there.push((&g.id, g.name.as_str(), ground)),
            None => missing |= g.map.is_some(),
        }
    }
    let changed = addresses.hold(there.iter().map(|(id, name, ground)| (Held((*id).clone(), Rc::downgrade(ground)), *name, &ground.field)));
    (changed, missing)
}

/// The addresses, reached only through `find`, which brings them up to date first.
#[derive(Clone, Copy)]
struct Index {
    addresses: StoredValue<Addresses<Held>, LocalStorage>,
    /// Moves when the addresses changed; computing it is what brings them up to date.
    turn: Memo<u32>,
    missing: Memo<bool>,
}

impl Index {
    fn new(core: Core, ui: Ui) -> Index {
        let addresses = StoredValue::new_local(Addresses::<Held>::default());
        let state = Memo::new(move |before: Option<&(u32, bool)>| {
            let (turn, _) = before.copied().unwrap_or_default();
            if !ui.searching.get() {
                return (turn, false);
            }
            let (changed, missing) = addresses.try_update_value(|a| hold(core, a)).unwrap_or_default();
            (turn + u32::from(changed), missing)
        });
        Index { addresses, turn: Memo::new(move |_| state.get().0), missing: Memo::new(move |_| state.get().1) }
    }

    fn find(self, core: Core, query: &str) -> Vec<(Fitness, Entry)> {
        // read, not only tracked: a memo that is only tracked is not computed
        self.turn.get();
        let entry = |hit: Hit<Held>| {
            let Held(gebiet, ground) = &hit.key;
            let ground = ground.upgrade()?;
            let house = &ground.field.houses[hit.house as usize];
            let name = core.peek(|i| i.device.world().gebiet(gebiet).map(|g| g.name.clone())).flatten()?;
            Some((hit.fitness, Entry::new(Kind::House, ground.field.address(house), name, Target::House(gebiet.clone(), house.key.clone()))))
        };
        self.addresses.with_value(|a| a.find(query, PER_KIND + 1)).into_iter().filter_map(entry).collect()
    }
}

#[derive(Clone, Copy)]
pub struct Finder {
    core: Core,
    ui: Ui,
    index: Index,
    all: Memo<Vec<Known>>,
    /// The map of a Gebiet is not here, so there may be an address that is not found.
    pub missing: Memo<bool>,
}

impl Finder {
    pub fn new(core: Core, ui: Ui) -> Finder {
        let index = Index::new(core, ui);
        // two steps: the words are taken apart when an entry is another one, not with every mark somebody sets
        let entries = Memo::new(move |_| if ui.searching.get() { entries(core) } else { Vec::new() });
        let all = Memo::new(move |_| entries.get().into_iter().map(Known::from).collect::<Vec<_>>());
        Finder { core, ui, index, all, missing: index.missing }
    }

    pub fn find(self, query: &str) -> Found {
        let houses = self.index.find(self.core, query);
        self.all.with(|all| search::find(all, query, houses))
    }

    /// The commands offered before anything is typed.
    pub fn often(self) -> Vec<Entry> {
        self.all.with(|all| Cmd::OFTEN.iter().filter_map(|c| all.iter().map(|k| &k.entry).find(|e| e.target == Target::Cmd(*c)).cloned()).collect())
    }

    /// What was opened last on this device and is still there for the person to see.
    pub fn recent(self) -> Vec<Entry> {
        self.ui.searching.track();
        recent::read(&kept(self.core).map(|(_, list)| list).unwrap_or_default()).into_iter().filter_map(|target| self.entry(target)).collect()
    }

    fn entry(self, target: Target) -> Option<Entry> {
        let Target::House(gebiet, key) = &target else {
            return self.all.with(|all| all.iter().map(|k| &k.entry).find(|e| e.target == target).cloned());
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
            Some(Place::Gruppe(g, _)) => Some(Target::Gruppe(g.clone())),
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
