//! Making the map of a Gebiet: the piece of each cell comes prepared from our own server or is made on this device, goes up, and is pinned.
use super::{derive, net, prepared, source, Core, Inner, Server, INNER};
use crate::{
    model::making::{Making, Step},
    text::t,
};
use fm_domain::{map::CellId, Body, GebietId, Reason};
use futures_util::{lock::Mutex, stream, StreamExt, TryStreamExt};
use leptos::prelude::*;
use std::{cell::RefCell, rc::Rc};

/// What came of making a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// It is pinned; the Gebiet holds so many houses.
    Houses(u32),
    /// The Gebiet is gone or has another outline since: whoever gave it that one makes its map, this one is for nobody.
    Overtaken,
}

impl Core {
    /// The outline of a Gebiet as it is now.
    fn outline(self, gebiet: &GebietId) -> Option<Vec<[f64; 2]>> {
        self.peek(|i| i.device.world().gebiet(gebiet).map(|g| g.ring.clone())).flatten()
    }

    /// Make the map of a Gebiet that has none (it was just drawn): derive the pieces of its cells from the source, upload them, pin them.
    /// The work of the device of whoever may draw it; every other device then only loads. `done` hears how many houses it holds; it is a
    /// plain closure, not a `Callback`: the work outlives the sheet that started it, and with it what that sheet owns.
    pub fn prepare_map(self, gebiet: &GebietId, done: impl FnOnce(Result<Made, Reason>) + 'static) {
        let Some(ring) = self.outline(gebiet) else { return done(Err(Reason::NotFound)) };
        let Some(cells) = fm_domain::map::cells_of(&ring) else { return done(Err(Reason::TooLarge { limit: fm_domain::map::MAX_PINS as u32 })) };
        let gebiet = gebiet.clone();
        if self.is_remote() {
            let name = self.peek(|i| i.device.world().gebiet(&gebiet).map(|g| g.name.clone())).flatten().unwrap_or_default();
            let parts = cells.len() as u32;
            let (g, making) = (gebiet.clone(), self.making);
            let started = crate::diag::now();
            let last = RefCell::new(vec![started; cells.len() + 1]);
            let this = Making::new(name, parts);
            let run = this.run;
            making.update(|m| {
                m.insert(gebiet.clone(), this);
            });
            // every step in the log too: which part of how many, which step (and server), how long the part took for the step before; no names
            let report = move |part: u32, step: Step| {
                let at = crate::diag::now();
                let before = last.borrow_mut().get_mut(part as usize).map_or(at, |last| std::mem::replace(last, at));
                let (what, host, level) = match &step {
                    Step::Loading => ("sucht vorbereitete Karte", String::new(), fm_diag::Level::Info),
                    Step::Asking(h) => ("fragt Kartendatenquelle", h.clone(), fm_diag::Level::Info),
                    Step::Deriving => ("berechnet Straßen", String::new(), fm_diag::Level::Info),
                    Step::Uploading => ("lädt hoch", String::new(), fm_diag::Level::Info),
                    Step::Pinning => ("ist oben", String::new(), fm_diag::Level::Info),
                    Step::Failed(why) => ("gescheitert", why.clone(), fm_diag::Level::Warn),
                };
                let mut fields = vec![("part", part.into()), ("parts", parts.into()), ("before_ms", (at - before).round().into())];
                if !host.is_empty() {
                    fields.push(("detail", host.into()));
                }
                fm_diag::emit(level, "map", Some("map.make"), &format!("Karte: {what}"), &fields);
                making.update(|m| {
                    if let Some(making) = m.get_mut(&g).filter(|m| m.run == run) {
                        making.at(part, step);
                    }
                });
            };
            wasm_bindgen_futures::spawn_local(async move {
                let mut out = prepare_remote(self, gebiet.clone(), &ring, cells, &report).await;
                // (whatever stopped it: it is not wanted any more)
                if self.outline(&gebiet).as_ref() != Some(&ring) {
                    out = Ok(Made::Overtaken);
                }
                let end = || {
                    making.update(|m| {
                        if m.get(&gebiet).is_some_and(|m| m.run == run) {
                            m.remove(&gebiet);
                        }
                    })
                };
                match &out {
                    Ok(Made::Overtaken) => end(),
                    Ok(Made::Houses(houses)) => {
                        let ms = crate::diag::now() - started;
                        fm_diag::observe("map.make_ms", ms);
                        let fields = [("houses", (*houses).into()), ("parts", parts.into()), ("ms", ms.round().into())];
                        fm_diag::emit(fm_diag::Level::Info, "map", Some("map.made"), "Karte gemacht", &fields);
                        end()
                    }
                    // a reason the source gave is said already; anything else in plain words
                    Err(reason) => {
                        if !making.with_untracked(|m| m.get(&gebiet).is_some_and(Making::failed)) {
                            report(1, Step::Failed(t().karte_daten_nicht_gemacht(crate::model::words::reason(reason))));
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
            done(self.pin(&gebiet, &ring, &named).await);
        });
    }

    /// Pin pieces that are uploaded (in the order of the Gebiet's cells); answers how many houses the Gebiet holds. What the pieces hold
    /// inside the outline is worked out on the background thread and kept for the map.
    pub(crate) async fn pin(self, gebiet: &GebietId, ring: &[[f64; 2]], named: &[(String, Rc<Vec<u8>>)]) -> Result<Made, Reason> {
        let cells = fm_domain::map::cells_of(ring).ok_or(Reason::BadValue)?;
        if cells.len() != named.len() {
            return Err(Reason::BadValue);
        }
        let (ground, engine) = derive::ground(named, ring).await.map_err(|_| Reason::BadValue)?;
        let houses = ground.field.houses.len() as u32;
        let pins = cells.into_iter().zip(named).map(|(cell, (name, _))| fm_domain::map::Pin { cell, name: name.clone() }).collect();
        // the map belongs to the outline: a new name or another Gruppe meanwhile takes nothing from it
        let now = self.peek(|i| i.device.world().gebiet(gebiet).filter(|g| g.ring == ring).map(|g| g.rev)).flatten();
        let Some(rev) = now else { return Ok(Made::Overtaken) };
        let body = Body::MapPin { gebiet: gebiet.clone(), base_rev: rev, map: ground.field.pinned(pins, engine) };
        self.check(&body)?;
        self.act(body);
        self.keep_ground(gebiet, named.iter().map(|(n, _)| n.clone()).collect(), ground);
        Ok(Made::Houses(houses))
    }
}

/// The piece of a cell made on this device from the map source; the bytes and their name.
async fn from_source(cell: CellId, part: u32, report: &impl Fn(u32, Step)) -> Result<(Vec<u8>, String), Reason> {
    let query = fm_maps::overpass_query(cell);
    let bytes = match source::fetch(&query, |host| report(part, Step::Asking(host.to_string()))).await {
        Ok(bytes) => bytes,
        Err(why) => {
            report(part, Step::Failed(why));
            return Err(Reason::Storage);
        }
    };
    report(part, Step::Deriving);
    // parsing, the street engine and the hash run on the background thread
    derive::sealed(Some(&bytes), cell).await.map_err(|_| Reason::BadValue)
}

/// A piece of map with its name.
type Named = (String, Rc<Vec<u8>>);

/// So many parts are loaded and uploaded at a time.
const AT_ONCE: usize = 4;

/// Make the map of a Gebiet on the real server: the piece of each cell, prepared or else made here from the raw data of the map source, is
/// uploaded by its name and pinned (ARCHITEKTUR.md §5; the device asks the map source, never the edge). `report` hears each step of each part.
async fn prepare_remote(core: Core, gebiet: GebietId, ring: &[[f64; 2]], cells: Vec<CellId>, report: &impl Fn(u32, Step)) -> Result<Made, Reason> {
    let lists = prepared::Lists::of(&cells).await;
    // the map source is everybody's: it is asked for one part after the other, and only once the last one is up (if none may be uploaded, it
    // is not asked for more)
    let source = Mutex::new(());
    let (lists, source) = (&lists, &source);
    let parts = cells.into_iter().zip(1..).map(|(cell, part)| async move {
        report(part, Step::Loading);
        let (piece, _turn) = match lists.piece(cell).await {
            Some(piece) => (piece, None),
            None => {
                let turn = source.lock().await;
                (from_source(cell, part, report).await?, Some(turn))
            }
        };
        upload(core, part, piece, report).await.map(|piece| (part, piece))
    });
    // as they come, so that the first failure ends it all; then in the order of the cells
    let mut named: Vec<(u32, Named)> = stream::iter(parts).buffer_unordered(AT_ONCE).try_collect().await?;
    named.sort_by_key(|(part, _)| *part);
    let named: Vec<_> = named.into_iter().map(|(_, piece)| piece).collect();
    core.pin(&gebiet, ring, &named).await
}

/// The piece goes up under its name, and is kept as loaded: opening the Gebiet next need not fetch it again.
async fn upload(core: Core, part: u32, (bytes, name): (Vec<u8>, String), report: &impl Fn(u32, Step)) -> Result<Named, Reason> {
    report(part, Step::Uploading);
    match net::call("PUT", &format!("/v7/pieces/{name}"), Some(bytes.clone()), false).await {
        Ok((200 | 201, _)) => {
            let bytes = Rc::new(bytes);
            core.with_remote(|r| {
                r.pieces.insert(name.clone(), bytes.clone());
            });
            report(part, Step::Pinning);
            Ok((name, bytes))
        }
        Ok((429, _)) => {
            report(part, Step::Failed(crate::model::words::MAPS_ENOUGH_TODAY.into()));
            Err(Reason::Storage)
        }
        Ok((403, _)) => Err(Reason::Forbidden { why: fm_domain::Why::MissingCapability }),
        _ => Err(Reason::Storage),
    }
}
