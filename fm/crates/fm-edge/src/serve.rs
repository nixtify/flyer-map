//! What the Durable Object of an Aktion answers over HTTP: the snapshot, a sheet, what happened since a position, and commands
//! pushed by a device that has no socket (their answers come back in the same request, once they are stored). The paths are those the edge
//! of 6 forwards to (`fm_directory::api::route::Part`).
use fm_aktion::{Aktion, Channel, Journal, Out, Read};
use fm_domain::{BlattId, Caller, LaufId, Reason};
use fm_protocol::{Push, Pushed, MAX_COMMANDS, MAX_PAGE_ENTRIES};
use serde_json::json;

/// The sender name of a push over HTTP; sockets are numbered from 1.
pub const HTTP: u64 = 0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Push,
    Snapshot,
    Sheet(BlattId),
    Catchup(u64),
    /// May the caller let guests into this Lauf? Asked by the directory, for an invitation; no device gets here.
    Guest(LaufId),
    /// May the caller be in this Lauf already? Asked by the directory when they redeem a link to it; no device gets here.
    Join(LaufId),
}

/// The longest name of a sheet: an id and the suffix of the second task.
const MAX_BLATT: usize = 66;

fn query<'a>(q: &'a str, name: &str) -> Option<&'a str> {
    q.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| v)
}

/// The part a path names (`/push`, `/snapshot`, `/marks?gebiet=…`, `/catchup?since=…`).
pub fn part(path_and_query: &str) -> Option<Part> {
    let (path, q) = path_and_query.split_once('?').unwrap_or((path_and_query, ""));
    match path {
        "/push" => Some(Part::Push),
        "/snapshot" => Some(Part::Snapshot),
        "/marks" => query(q, "gebiet").filter(|g| !g.is_empty() && g.len() <= MAX_BLATT).map(|g| Part::Sheet(BlattId::from(g.to_string()))),
        "/guest" => query(q, "lauf").map(|id| Part::Guest(LaufId::new(id))),
        "/join" => query(q, "lauf").map(|id| Part::Join(LaufId::new(id))),
        "/catchup" => query(q, "since").and_then(|s| s.parse().ok()).map(Part::Catchup),
        _ => None,
    }
}

pub struct Served {
    pub status: u16,
    pub body: Vec<u8>,
    /// What the live channel is to do because of it (a push is told to the sockets too).
    pub outs: Vec<Out>,
}

fn json_of(status: u16, value: serde_json::Value) -> Served {
    Served { status, body: value.to_string().into_bytes(), outs: Vec::new() }
}

fn refused(reason: &Reason) -> Served {
    let status = match reason {
        Reason::Forbidden { .. } => 403,
        Reason::NotFound => 404,
        Reason::Storage => 503,
        Reason::Quota => 429,
        _ => 400,
    };
    json_of(status, json!({ "error": reason }))
}

pub fn serve<J: Journal>(aktion: &mut Aktion<J>, channel: &mut Channel, caller: &Caller, part: Part, body: &[u8], now: u64) -> Served {
    // A read sees only what is stored. A sheet and what was missed are read as they are stored; the world lies in memory with the open beat in it, so
    // that is stored now, early: the sockets hear it as with any beat, and the next beat simply has less to do. It costs a row of its own.
    let early = match part {
        Part::Push => false,
        Part::Snapshot | Part::Guest(_) | Part::Join(_) => aktion.store_first(Read::World),
        Part::Sheet(_) | Part::Catchup(_) => aktion.store_first(Read::Stored),
    };
    let early = if early { channel.commit(aktion, now) } else { Vec::new() };
    let mut served = answer(aktion, channel, caller, part, body, now);
    if !early.is_empty() {
        let mut outs = early;
        outs.append(&mut served.outs);
        served.outs = outs;
    }
    served
}

fn answer<J: Journal>(aktion: &mut Aktion<J>, channel: &mut Channel, caller: &Caller, part: Part, body: &[u8], now: u64) -> Served {
    match part {
        Part::Snapshot => match aktion.snapshot(caller, now) {
            Ok(s) => json_of(200, serde_json::to_value(s).unwrap_or_default()),
            Err(r) => refused(&r),
        },
        Part::Sheet(blatt) => match aktion.sheet(caller, &blatt, now) {
            Ok(bytes) => Served { status: 200, body: bytes.to_json(), outs: Vec::new() },
            Err(r) => refused(&r),
        },
        Part::Catchup(since) => match aktion.catchup(caller, since, MAX_PAGE_ENTRIES, now) {
            Ok(c) => json_of(200, serde_json::to_value(c).unwrap_or_default()),
            Err(r) => refused(&r),
        },
        Part::Guest(lauf) => match fm_domain::judge::guest(aktion.world(), &aktion.ctx(caller, now), &lauf) {
            Ok(grant) => json_of(200, serde_json::to_value(grant).unwrap_or_default()),
            Err(r) => refused(&r),
        },
        Part::Join(lauf) => match fm_domain::judge::may_join(aktion.world(), &aktion.ctx(caller, now), &lauf) {
            Ok(()) => json_of(200, json!({})),
            Err(r) => refused(&r),
        },
        Part::Push => {
            let Ok(push) = serde_json::from_slice::<Push>(body) else { return json_of(400, json!({ "error": "malformed" })) };
            if push.commands.len() > MAX_COMMANDS {
                return json_of(413, json!({ "error": "too_many_commands", "limit": MAX_COMMANDS }));
            }
            if !aktion.ctx(caller, now).may_send(caller, aktion.world()) {
                return refused(&Reason::Forbidden { why: fm_domain::Why::NoGrant });
            }
            for command in push.commands {
                aktion.submit(HTTP, caller, command, now);
            }
            // stored at once: whoever pushes over HTTP waits for the answer, and the sockets hear it with the same beat
            let (outs, answers) = channel.commit_answering(aktion, now, Some(HTTP));
            Served { outs, ..json_of(200, serde_json::to_value(Pushed { answers, head: aktion.head() }).unwrap_or_default()) }
        }
    }
}
