//! The app's one connection to its data: the device (`fm_client::Device`, the same state machine the simulation proves) and the server it
//! talks to: the try-out Aktion on the device itself (`fm_local`), or the real server over the network ([`remote`]). The interface never
//! holds data of its own: it reads through [`Core`] and re-reads when `rev` moves.
mod derive;
pub mod directory;
mod ground;
mod heard;
mod holds;
mod hosting;
pub mod meldung;
pub(crate) mod net;
pub mod passkey;
mod prepared;
pub mod remote;
mod run;
pub mod scan;
pub mod setup;
pub mod source;
pub(crate) mod store;
mod tabs;

use fm_client::{Device, Do};
use fm_domain::{BlattId, Body, CommandId, GebietId, Key, NoteId, Reason, Status};
use fm_local::{Local, Persona};
pub use ground::Ground;
pub use heard::{snack_of, Heard};
use leptos::prelude::*;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

/// Does the running Aktion keep its edits on this device (a real one), or not (the try-out)? `None` when nothing runs. It can be told from
/// inside a fault too, while the Aktion itself is borrowed.
pub fn kept_on_device() -> Option<bool> {
    KEPT.get()
}

/// The server the device talks to.
pub enum Server {
    Local(Box<Local>),
    Remote(Box<remote::Remote>),
}

pub struct Inner {
    pub server: Server,
    pub device: Device,
    /// Put together from the pinned pieces, per Gebiet and the pins they were made from.
    grounds: HashMap<GebietId, (Vec<String>, Rc<Ground>)>,
    /// Being put together on the background thread, and the pins that could not be (their pieces are not what their names say).
    grounding: std::collections::HashSet<GebietId>,
    unusable: HashMap<GebietId, Vec<String>>,
    /// Who needs which sheet.
    holds: holds::Holds,
    next_beat: u64,
    /// The minute (since the epoch) the views last saw.
    minute: u64,
}

impl Inner {
    /// For the diagnostics: Gebiete whose houses are held, being put together, unusable; houses and street pieces held.
    pub fn grounds_held(&self) -> (usize, usize, usize, usize, usize) {
        let (houses, streets) = self.grounds.values().fold((0, 0), |(h, s), (_, g)| (h + g.field.houses.len(), s + g.field.streets.len()));
        (self.grounds.len(), self.grounding.len(), self.unusable.len(), houses, streets)
    }
}

thread_local! {
    pub(super) static INNER: RefCell<Option<Inner>> = const { RefCell::new(None) };
    pub(super) static KEPT: Cell<Option<bool>> = const { Cell::new(None) };
}

/// The handle the interface holds. It is `Copy`: every closure can have one.
#[derive(Clone, Copy)]
pub struct Core {
    /// Moves whenever anything the person can see may have changed, and with every new minute (what is shown can depend on the time: how long
    /// a Lauf has been going, a right that ends). While nothing happens it stands still, and with it every view.
    pub rev: RwSignal<u64>,
    /// The last thing heard (for the snackbar and the banner).
    pub heard: RwSignal<Option<(u64, Heard)>>,
    /// The persona the app is tried as (the try-out only).
    pub persona: RwSignal<Option<Persona>>,
    /// An Aktion is open (tried or real).
    pub running: RwSignal<bool>,
    /// The maps being made on this device, and those that failed (shown until tried again or left).
    pub making: RwSignal<std::collections::BTreeMap<GebietId, crate::model::making::Making>>,
}

pub(super) const MINUTE_MS: u64 = 60_000;

pub fn now() -> u64 {
    js_sys::Date::now() as u64
}

impl Core {
    pub fn new() -> Core {
        let core = Core {
            rev: RwSignal::new(0),
            heard: RwSignal::new(None),
            persona: RwSignal::new(None),
            running: RwSignal::new(false),
            making: RwSignal::new(Default::default()),
        };
        // what was laid out on the background thread went with it: the opened Gebiete are put together again
        derive::when_lost(move || {
            INNER.with(|i| {
                if let Some(inner) = i.borrow_mut().as_mut() {
                    inner.grounds.clear();
                }
            });
            core.rev.update(|r| *r += 1);
        });
        core
    }

    /// Start (or start over) as `persona`: a fresh try-out Aktion and a fresh device.
    pub fn start(self, persona: Persona) {
        let at = now();
        let search = web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default();
        let asked = |what: &str| search.split(['?', '&']).any(|p| p == what);
        // `?stadt`: a whole city instead of the small town, for measuring (scripts/fm-e2e/measure-city.mjs)
        let local = if asked("stadt") { Local::city(persona, at) } else { Local::new(persona, at) };
        // `?allein`: nobody else marks meanwhile, for comparing the map before and after (scripts/fm-e2e/bench-flow.mjs)
        let local = if asked("allein") { local.alone() } else { local };
        let node = format!("w{}", at % 1_000_000);
        let device = Device::new(fm_local::frame(), local.me().clone(), &node, fm_client::Config::default(), None, None, at);
        INNER.with(|i| {
            *i.borrow_mut() = Some(Inner {
                server: Server::Local(Box::new(local)),
                device,
                grounds: HashMap::new(),
                grounding: Default::default(),
                unusable: HashMap::new(),
                holds: Default::default(),
                next_beat: at,
                minute: at / MINUTE_MS,
            })
        });
        KEPT.set(Some(false));
        self.persona.set(Some(persona));
        self.running.set(true);
        self.pulse();
    }

    pub fn stop(self) {
        INNER.with(|i| {
            if let Some(Inner { server: Server::Remote(r), .. }) = i.borrow_mut().as_mut() {
                r.close();
            }
            *i.borrow_mut() = None
        });
        KEPT.set(None);
        self.persona.set(None);
        self.running.set(false);
        self.rev.update(|r| *r += 1);
    }

    /// Read the state. `None` before [`Core::start`]. Tracks `rev`, so a view that reads through here follows every change.
    pub fn read<T>(self, f: impl FnOnce(&Inner) -> T) -> Option<T> {
        self.rev.track();
        INNER.with(|i| i.borrow().as_ref().map(f))
    }

    /// Read without following changes (in event handlers).
    pub fn peek<T>(self, f: impl FnOnce(&Inner) -> T) -> Option<T> {
        INNER.with(|i| i.borrow().as_ref().map(f))
    }

    fn change<T>(self, f: impl FnOnce(&mut Inner, u64) -> (T, Vec<Do>)) -> Option<T> {
        let value = self.step(f)?;
        self.rev.update(|r| *r += 1);
        Some(value)
    }

    /// Let something happen to the device and do what it says, without a word to the views.
    fn step<T>(self, f: impl FnOnce(&mut Inner, u64) -> (T, Vec<Do>)) -> Option<T> {
        let at = now();
        let out = INNER.with(|i| {
            let mut guard = i.borrow_mut();
            let inner = guard.as_mut()?;
            if tabs::look(inner, self, at).is_none() {
                return Some(None);
            }
            let (value, dos) = f(inner, at);
            Some(Some((value, run::run(inner, dos, at, self))))
        })?;
        let Some((value, heard)) = out else {
            self.stop();
            return None;
        };
        self.tell(heard);
        Some(value)
    }

    fn tell(self, heard: Vec<Heard>) {
        if let Some(last) = heard.into_iter().last() {
            self.heard.set(Some((now(), last)));
        }
    }

    /// The clock moved: the device sends on its beat, the server stores on its own. Called several times a second, so the views hear of it
    /// only when something came of it: the device has something to do, or the try-out server said something (who is online, how far a Gebiet
    /// is: the device takes that in without anything to do).
    pub fn pulse(self) {
        let moved = self.step(|inner, at| {
            tabs::tick(inner, self, at);
            let mut dos = inner.device.tick(at);
            let mut told = false;
            // the try-out server keeps its own beat; the real one keeps it on Cloudflare
            if let Server::Local(local) = &mut inner.server {
                if at >= inner.next_beat {
                    inner.next_beat = at + u64::from(fm_local::PACE_MS);
                    for msg in local.beat(at) {
                        told = true;
                        dos.extend(inner.device.frame(msg, at));
                    }
                }
            }
            let minute = at / MINUTE_MS;
            let turned = std::mem::replace(&mut inner.minute, minute) != minute;
            (turned || told || !dos.is_empty(), dos)
        });
        if moved == Some(true) {
            self.rev.update(|r| *r += 1);
        }
    }

    pub fn mark(self, gebiet: &GebietId, keys: &[Key], status: Status) -> Result<(), Reason> {
        let blatt = BlattId::own(gebiet);
        let marked = self.change(|inner, at| match inner.device.mark(&blatt, keys, status, at) {
            Ok(dos) => (Ok(()), dos),
            Err(reason) => (Err(reason), Vec::new()),
        });
        self.keep_lauf();
        marked.unwrap_or(Err(Reason::NotFound))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn note(
        self,
        id: Option<NoteId>,
        gebiet: &GebietId,
        key: &Key,
        flag: Option<fm_domain::note::Flag>,
        text: &str,
        pin: Option<&fm_domain::note::Pin>,
        deleted: bool,
    ) -> Result<NoteId, Reason> {
        let noted = self.change(|inner, at| match inner.device.note(id, &BlattId::own(gebiet), key, flag, text, pin, deleted, at) {
            Ok((id, dos)) => (Ok(id), dos),
            Err(reason) => (Err(reason), Vec::new()),
        });
        self.keep_lauf();
        noted.unwrap_or(Err(Reason::NotFound))
    }

    /// Would the rules take this now? (Judged on the device, at once; the server decides.)
    pub fn check(self, body: &Body) -> Result<(), Reason> {
        self.peek(|inner| inner.device.check(body, now())).unwrap_or(Err(Reason::NotFound))
    }

    pub fn act(self, body: Body) -> Option<CommandId> {
        self.change(|inner, at| inner.device.act(body, at))
    }

    /// Out with this Lauf, or with none: the others see it (FEATURES.md N5).
    pub fn join_lauf(self, lauf: Option<fm_domain::LaufId>) {
        let _ = self.change(|inner, _| ((), inner.device.join(lauf)));
        self.keep_lauf();
    }

    /// Are the houses of the Gebiet here, or were they and it needs only a look whether its pieces are still those?
    pub fn has_ground(self, gebiet: &GebietId) -> bool {
        self.peek(|i| i.grounds.contains_key(gebiet)).unwrap_or(false)
    }

    /// How many Gebiete are being put together on the background thread.
    pub fn grounding(self) -> usize {
        self.peek(|i| i.grounding.len()).unwrap_or(0)
    }

    /// The houses and streets of a Gebiet: put together once from its pinned pieces on the background thread, then kept. `None` until
    /// they are there; the screens look again when `rev` moves.
    pub fn ground(self, gebiet: &GebietId) -> Option<Rc<Ground>> {
        let job = INNER.with(|i| {
            let mut guard = i.borrow_mut();
            let inner = guard.as_mut()?;
            let g = inner.device.world().gebiet(gebiet)?.clone();
            let names: Vec<String> = g.map.as_ref()?.pins.iter().map(|p| p.name.clone()).collect();
            if let Some((made_of, ground)) = inner.grounds.get(gebiet) {
                if *made_of == names {
                    return Some(Err(ground.clone()));
                }
            }
            if inner.grounding.contains(gebiet) || inner.unusable.get(gebiet) == Some(&names) {
                return None;
            }
            // the pieces as the store holds them (the try-out server, or R2 through the network)
            let named: Vec<(String, Rc<Vec<u8>>)> = match &mut inner.server {
                Server::Local(local) => names.iter().map(|n| Some((n.clone(), Rc::new(local.piece(n)?.to_vec())))).collect::<Option<_>>()?,
                Server::Remote(remote) => {
                    let missing: Vec<String> = names.iter().filter(|n| !remote.pieces.contains_key(*n)).cloned().collect();
                    if !missing.is_empty() {
                        for n in missing {
                            remote.load_piece(self, &n);
                        }
                        return None;
                    }
                    names.iter().map(|n| (n.clone(), remote.pieces[n].clone())).collect()
                }
            };
            inner.grounding.insert(gebiet.clone());
            Some(Ok((named, g.ring.clone(), names)))
        })?;
        let (named, ring, names) = match job {
            Err(ground) => return Some(ground),
            Ok(job) => job,
        };
        let gebiet = gebiet.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let made = derive::ground(&named, &ring).await;
            INNER.with(|i| {
                let mut guard = i.borrow_mut();
                let Some(inner) = guard.as_mut() else { return };
                inner.grounding.remove(&gebiet);
                match made {
                    Ok((ground, _)) => {
                        inner.grounds.insert(gebiet, (names, Rc::new(ground)));
                    }
                    // not asked again for the same pins: a new pin or a reload tries again
                    Err(derive::Failed::Lost) => {}
                    Err(derive::Failed::Unusable) => {
                        inner.unusable.insert(gebiet, names);
                    }
                }
            });
            self.rev.update(|r| *r += 1);
        });
        None
    }

    /// The map was made on this device: keep what it holds, so that opening it puts nothing together again.
    pub(crate) fn keep_ground(self, gebiet: &GebietId, names: Vec<String>, ground: Ground) {
        INNER.with(|i| {
            if let Some(inner) = i.borrow_mut().as_mut() {
                inner.grounds.insert(gebiet.clone(), (names, Rc::new(ground)));
            }
        });
    }

    /// Make the map of a Gebiet that has none (it was just drawn): derive the pieces of its cells from the source, upload them, pin them.
    /// The work of the device of whoever may draw it; every other device then only loads. `done` hears how many houses it holds; it is a
    /// plain closure, not a `Callback`: the work outlives the sheet that started it, and with it what that sheet owns.
    pub fn prepare_map(self, gebiet: &GebietId, done: impl FnOnce(Result<u32, Reason>) + 'static) {
        let Some((ring, rev)) = self.peek(|i| i.device.world().gebiet(gebiet).map(|g| (g.ring.clone(), g.rev))).flatten() else {
            return done(Err(Reason::NotFound));
        };
        let Some(cells) = fm_domain::map::cells_of(&ring) else { return done(Err(Reason::TooLarge { limit: fm_domain::map::MAX_PINS as u32 })) };
        let gebiet = gebiet.clone();
        if self.is_remote() {
            let name = self.peek(|i| i.device.world().gebiet(&gebiet).map(|g| g.name.clone())).flatten().unwrap_or_default();
            let parts = cells.len() as u32;
            let (g, making) = (gebiet.clone(), self.making);
            let started = crate::diag::now();
            let last = RefCell::new(vec![started; cells.len() + 1]);
            making.update(|m| {
                m.insert(gebiet.clone(), crate::model::making::Making::new(name, parts));
            });
            // every step in the log too: which part of how many, which step (and server), how long the part took for the step before; no names
            let report = move |part: u32, step: crate::model::making::Step| {
                let at = crate::diag::now();
                let before = last.borrow_mut().get_mut(part as usize).map_or(at, |last| std::mem::replace(last, at));
                let (what, host, level) = match &step {
                    crate::model::making::Step::Loading => ("sucht vorbereitete Karte", String::new(), fm_diag::Level::Info),
                    crate::model::making::Step::Asking(h) => ("fragt Kartendatenquelle", h.clone(), fm_diag::Level::Info),
                    crate::model::making::Step::Deriving => ("berechnet Straßen", String::new(), fm_diag::Level::Info),
                    crate::model::making::Step::Uploading => ("lädt hoch", String::new(), fm_diag::Level::Info),
                    crate::model::making::Step::Pinning => ("ist oben", String::new(), fm_diag::Level::Info),
                    crate::model::making::Step::Failed(why) => ("gescheitert", why.clone(), fm_diag::Level::Warn),
                };
                let mut fields = vec![("part", part.into()), ("parts", parts.into()), ("before_ms", (at - before).round().into())];
                if !host.is_empty() {
                    fields.push(("detail", host.into()));
                }
                fm_diag::emit(level, "map", Some("map.make"), &format!("Karte: {what}"), &fields);
                making.update(|m| {
                    if let Some(making) = m.get_mut(&g) {
                        making.at(part, step);
                    }
                });
            };
            wasm_bindgen_futures::spawn_local(async move {
                let out = run::prepare_remote(self, gebiet.clone(), ring, rev, cells, &report).await;
                match &out {
                    Ok(houses) => {
                        fm_diag::observe("map.make_ms", crate::diag::now() - started);
                        fm_diag::emit(
                            fm_diag::Level::Info,
                            "map",
                            Some("map.made"),
                            "Karte gemacht",
                            &[("houses", (*houses).into()), ("parts", parts.into()), ("ms", (crate::diag::now() - started).round().into())],
                        );
                        making.update(|m| {
                            m.remove(&gebiet);
                        })
                    }
                    // a reason the source gave is said already; anything else in plain words
                    Err(reason) => {
                        if !making.with_untracked(|m| m.get(&gebiet).is_some_and(crate::model::making::Making::failed)) {
                            report(1, crate::model::making::Step::Failed(format!("Karte nicht gemacht: {}", crate::model::words::reason(reason))));
                        }
                    }
                }
                done(out)
            });
            return;
        }
        // the try-out Aktion: the made-up source, derived on the background thread, kept by the server in memory (about a second: no steps
        // are shown for it, they would cost the main thread more than they tell)
        wasm_bindgen_futures::spawn_local(async move {
            let mut named = Vec::new();
            for cell in cells {
                let Ok((bytes, name)) = derive::sealed(None, cell).await else { return done(Err(Reason::BadValue)) };
                let bytes = Rc::new(bytes);
                let kept = INNER.with(|i| match i.borrow_mut().as_mut() {
                    Some(Inner { server: Server::Local(local), .. }) => {
                        local.keep_made_here(name.clone(), bytes.to_vec());
                        true
                    }
                    // the Aktion was left meanwhile
                    _ => false,
                });
                if !kept {
                    return done(Err(Reason::NotFound));
                }
                named.push((name, bytes));
            }
            done(self.pin(&gebiet, &ring, rev, &named).await);
        });
    }

    /// Pin pieces that are uploaded (in the order of the Gebiet's cells); answers how many houses the Gebiet holds. What the pieces hold
    /// inside the outline is worked out on the background thread and kept for the map.
    pub(crate) async fn pin(self, gebiet: &GebietId, ring: &[[f64; 2]], rev: u64, named: &[(String, Rc<Vec<u8>>)]) -> Result<u32, Reason> {
        let cells = fm_domain::map::cells_of(ring).ok_or(Reason::BadValue)?;
        if cells.len() != named.len() {
            return Err(Reason::BadValue);
        }
        let (ground, engine) = derive::ground(named, ring).await.map_err(|_| Reason::BadValue)?;
        let houses = ground.field.houses.len() as u32;
        let pins = cells.into_iter().zip(named).map(|(cell, (name, _))| fm_domain::map::Pin { cell, name: name.clone() }).collect();
        let body = Body::MapPin { gebiet: gebiet.clone(), base_rev: rev, map: ground.field.pinned(pins, engine) };
        self.check(&body)?;
        self.act(body);
        self.keep_ground(gebiet, named.iter().map(|(n, _)| n.clone()).collect(), ground);
        Ok(houses)
    }

    /// Make an invitation; `done` hears it with its code, or why there is none.
    pub fn invite(self, offer: fm_protocol::Offer, done: impl FnOnce(Result<fm_protocol::Invite, String>) + 'static) {
        if self.is_remote() {
            wasm_bindgen_futures::spawn_local(async move { done(directory::invite(self, offer).await) });
            return;
        }
        let made = INNER.with(|i| match i.borrow_mut().as_mut().map(|inner| &mut inner.server) {
            Some(Server::Local(local)) => local.invite(offer, now()),
            _ => Err(Reason::NotFound),
        });
        self.rev.update(|r| *r += 1);
        done(made.map_err(|r| crate::text::t().allgemein_geht_nicht(crate::model::words::reason(&r))));
    }

    /// Ask the directory about the people of the Aktion.
    pub fn people(self, ask: fm_protocol::PeopleAsk) -> Result<fm_protocol::People, Reason> {
        if self.is_remote() {
            // the directory answers later; the screens show what it last said and look again when it answers
            if ask != fm_protocol::PeopleAsk::List {
                directory::ask(self, ask);
            }
            return Ok(self.peek_remote(|r| r.people.clone()).flatten().unwrap_or_default());
        }
        let changes = ask != fm_protocol::PeopleAsk::List;
        let out = INNER.with(|i| {
            i.borrow_mut().as_mut().and_then(|inner| match &mut inner.server {
                Server::Local(local) => Some(local.people(ask, now())),
                Server::Remote(_) => None,
            })
        });
        if changes {
            self.rev.update(|r| *r += 1);
        }
        out.unwrap_or(Err(Reason::NotFound))
    }
}

impl Default for Core {
    fn default() -> Core {
        Core::new()
    }
}
