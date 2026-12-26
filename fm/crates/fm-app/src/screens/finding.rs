//! What the search bar finds: commands, Gebiete, Läufe and people as they are now, and the addresses of every Gebiet the person sees. The
//! maps of the Gebiete are loaded when the search needs them, not before, and each is read into the addresses once.
use crate::{
    app::state::Ui,
    core::{Core, Ground},
    model::{
        addresses::{Addresses, Hit},
        overview,
        search::{self, Cmd, Entry, Kind, Target},
    },
    screens::beitreten::can_join,
    text::t,
};
use fm_domain::GebietId;
use fm_protocol::PeopleAsk;
use leptos::prelude::*;
use std::rc::{Rc, Weak};

/// So many results are shown.
const SHOWN: usize = 8;

/// A Gebiet with its houses as they were read: a new map is another `Ground`. The search does not keep a map that nothing else needs.
#[derive(Clone)]
struct Held(GebietId, Weak<Ground>);

impl PartialEq for Held {
    fn eq(&self, other: &Held) -> bool {
        self.0 == other.0 && Weak::ptr_eq(&self.1, &other.1)
    }
}

/// Everything but the addresses.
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
    if can_join(core) {
        out.push(cmd(t.beitreten_titel(), t.suche_beitreten_auch(), Cmd::Join));
    }
    out.push(cmd(t.navigation_einstellungen(), t.suche_einstellungen_auch(), Cmd::Settings));
    out.push(cmd(t.navigation_hilfe(), t.suche_hilfe_auch(), Cmd::Help));
    if crate::screens::meldung::can_report(core) {
        out.push(cmd(t.meldung_melden(), t.hilfe_melden_auch(), Cmd::Report));
        out.push(cmd(t.meldung_idee_einreichen(), t.meldung_idee_auch(), Cmd::Idea));
    }
    out.push(cmd(t.suche_dunkel(), t.suche_dunkel_auch(), Cmd::Dark));
    out.push(cmd(t.suche_hell(), t.suche_hell_auch(), Cmd::Light));
    out.push(cmd(t.karte_alle_gebiete(), t.suche_alle_gebiete_auch(), Cmd::ShowAll));
    out.push(cmd(t.suche_verlassen(), t.suche_verlassen_auch(), Cmd::Leave));
    for h in world.gebiete.values().filter(|h| !h.deleted) {
        let g = &h.value;
        let houses = core.ground(&g.id).map_or(0, |gr| gr.field.houses.len() as u32);
        out.push(Entry::new(Kind::Gebiet, g.name.clone(), overview::gebiet_line(&world, g, houses), Target::Gebiet(g.id.clone())));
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

    fn find(self, core: Core, query: &str) -> Vec<(u32, Entry)> {
        // read, not only tracked: a memo that is only tracked is not computed
        self.turn.get();
        let entry = |hit: Hit<Held>| {
            let Held(gebiet, ground) = &hit.key;
            let ground = ground.upgrade()?;
            let house = &ground.field.houses[hit.house as usize];
            let name = core.peek(|i| i.device.world().gebiet(gebiet).map(|g| g.name.clone())).flatten()?;
            Some((hit.score, Entry::new(Kind::Street, ground.field.address(house), name, Target::House(gebiet.clone(), house.key.clone()))))
        };
        self.addresses.with_value(|a| a.find(query, SHOWN)).into_iter().filter_map(entry).collect()
    }
}

#[derive(Clone, Copy)]
pub struct Finder {
    pub found: Memo<Vec<Entry>>,
    /// The map of a Gebiet is not here, so there may be an address that is not found.
    pub missing: Memo<bool>,
}

impl Finder {
    pub fn new(core: Core, ui: Ui) -> Finder {
        let index = Index::new(core, ui);
        let all = Memo::new(move |_| if ui.searching.get() { entries(core) } else { Vec::new() });
        let found = Memo::new(move |_| {
            let query = ui.search.get();
            if query.trim().is_empty() {
                return all.with(|all| all.iter().filter(|e| e.kind == Kind::Command).take(6).cloned().collect());
            }
            let houses = index.find(core, &query);
            all.with(|all| search::find(all, &query, houses, SHOWN))
        });
        Finder { found, missing: index.missing }
    }
}
