//! Doing what the device says. The try-out server answers at once (it is in the same process); the real one later, through the network
//! host, whose answers come back through [`Core::feed`].
use super::{net, remote, Core, Heard, Inner, Server};
use fm_client::{Do, Notice};
use fm_domain::{map::CellId, GebietId, Reason};
use futures_util::{lock::Mutex, stream, StreamExt, TryStreamExt};
use std::rc::Rc;

fn heard(notice: Notice) -> Heard {
    match notice {
        Notice::Rejected { reason, .. } | Notice::Refused { reason, .. } => Heard::No(reason),
        Notice::Later => Heard::Later,
        Notice::Shut => Heard::Shut,
        Notice::Update => Heard::Update,
    }
}

/// Do what the device says, until it says nothing more (bounded, so that a fault in a state machine cannot hang the page).
pub fn run(inner: &mut Inner, dos: Vec<Do>, at: u64, core: Core) -> Vec<Heard> {
    let mut told = Vec::new();
    let mut todo = dos;
    for _ in 0..64 {
        if todo.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for what in todo {
            fm_diag::count(do_name(&what), 1);
            if let Do::Tell(notice) = what {
                note(&notice);
                let heard = heard(notice);
                if let Server::Remote(r) = &inner.server {
                    r.pass_on(&heard);
                }
                told.push(heard);
                continue;
            }
            match &mut inner.server {
                Server::Remote(r) => told.extend(remote::carry_out(r, core, what, &inner.device)),
                Server::Local(local) => match what {
                    Do::Connect => {
                        next.extend(inner.device.connected());
                        for msg in local.connect(at) {
                            next.extend(inner.device.frame(msg, at));
                        }
                    }
                    Do::Send(msg) => {
                        for back in local.send(msg, at) {
                            next.extend(inner.device.frame(back, at));
                        }
                    }
                    Do::FetchSnapshot => match local.snapshot(at) {
                        Ok(s) => next.extend(inner.device.got_snapshot(s, at)),
                        Err(r) => next.extend(inner.device.refused(None, &r, at)),
                    },
                    Do::FetchSheet(g) => match local.sheet(&g, at) {
                        Ok(p) => next.extend(inner.device.got_sheet(p, at)),
                        Err(r) => next.extend(inner.device.refused(Some(&g), &r, at)),
                    },
                    // (nobody is ever put out of the try-out)
                    Do::HandIn(_) => next.extend(inner.device.handed_in(None, at)),
                    // the try-out Aktion lives in memory: there is nothing to keep across a reload
                    Do::SaveOutbox | Do::SaveBase | Do::Tell(_) => {}
                },
            }
        }
        todo = next;
    }
    told
}

/// What the device asked for, as a counter of the diagnostics.
fn do_name(what: &Do) -> &'static str {
    match what {
        Do::Connect => "sync.connect",
        Do::Send(_) => "sync.send",
        Do::HandIn(_) => "sync.hand_in",
        Do::FetchSnapshot => "sync.fetch.snapshot",
        Do::FetchSheet(_) => "sync.fetch.sheet",
        Do::SaveOutbox => "store.save.outbox",
        Do::SaveBase => "store.save.base",
        Do::Tell(_) => "sync.notice",
    }
}

/// What the person is told, in the log too (the reason as its code, never the text of the edit).
fn note(notice: &fm_client::Notice) {
    use fm_client::Notice;
    let (code, level, text) = match notice {
        Notice::Rejected { .. } => ("sync.rejected", fm_diag::Level::Warn, "Änderung vom Server abgelehnt"),
        Notice::Refused { .. } => ("sync.refused", fm_diag::Level::Warn, "Markierung vom Server abgelehnt"),
        Notice::Update => ("sync.update", fm_diag::Level::Warn, "Server spricht ein neueres Protokoll"),
        Notice::Shut => ("sync.shut", fm_diag::Level::Warn, "Kein Zugang mehr zur Aktion"),
        Notice::Later => ("sync.later", fm_diag::Level::Warn, "Server für heute ausgelastet"),
    };
    fm_diag::count(code, 1);
    let why = match notice {
        Notice::Rejected { reason, .. } | Notice::Refused { reason, .. } => format!("{reason:?}").split([' ', '{', '(']).next().unwrap_or("").to_string(),
        _ => String::new(),
    };
    fm_diag::emit(level, "sync", Some(code), text, &[("why", why.into())]);
}

/// The piece of a cell made on this device from the map source; the bytes and their name.
async fn from_source(cell: CellId, part: u32, report: &impl Fn(u32, crate::model::making::Step)) -> Result<(Vec<u8>, String), Reason> {
    use crate::model::making::Step;
    let query = fm_maps::overpass_query(cell);
    let bytes = match super::source::fetch(&query, |host| report(part, Step::Asking(host.to_string()))).await {
        Ok(bytes) => bytes,
        Err(why) => {
            report(part, Step::Failed(why));
            return Err(Reason::Storage);
        }
    };
    report(part, Step::Deriving);
    // parsing, the street engine and the hash run on the background thread
    super::derive::sealed(Some(&bytes), cell).await.map_err(|_| Reason::BadValue)
}

/// A piece of map with its name.
type Named = (String, Rc<Vec<u8>>);

/// So many parts are loaded and uploaded at a time.
const AT_ONCE: usize = 4;

/// Make the map of a Gebiet on the real server: the piece of each cell, prepared or else made here from the raw data of the map source, is
/// uploaded by its name and pinned (ARCHITEKTUR.md §5; the device asks the map source, never the edge). `report` hears each step of each part.
pub async fn prepare_remote(
    core: Core,
    gebiet: GebietId,
    ring: Vec<[f64; 2]>,
    rev: u64,
    cells: Vec<CellId>,
    report: &impl Fn(u32, crate::model::making::Step),
) -> Result<u32, Reason> {
    use crate::model::making::Step;
    let lists = super::prepared::Lists::of(&cells).await;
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
    core.pin(&gebiet, &ring, rev, &named).await
}

/// The piece goes up under its name, and is kept as loaded: opening the Gebiet next need not fetch it again.
async fn upload(core: Core, part: u32, (bytes, name): (Vec<u8>, String), report: &impl Fn(u32, crate::model::making::Step)) -> Result<Named, Reason> {
    use crate::model::making::Step;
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
