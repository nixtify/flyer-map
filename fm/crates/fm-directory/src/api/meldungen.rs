//! Reports from the app: anybody signed in reports a fault or an idea in an Aktion they may enter; who manages the Aktion reads them and ticks
//! them off. A Meldung does not say who reported it, and nothing of it goes to the audit or the server's log. Only the counts of the day know the
//! person and the session; [`meldungen::sweep`] forgets them.
use super::{opt_int, opt_text, text, Ctx};
use crate::{
    directory::{
        aktionen,
        meldungen::{self, Filter, MeldungRow},
        quota,
    },
    error::{fail, Code, Done},
};
use fm_host::{db::Db, http::response::Response};
use fm_identity::{Action, AktionId, OrgId, Resource};
pub use fm_protocol::meldung::{BEREICHE, MAX_BILD, MAX_LOG, MAX_TEXT, PER_DEVICE};
use serde_json::json;

/// A log is JSON inside JSON: every quotation mark in it is escaped on the way.
const MAX_BODY: usize = 2 * MAX_LOG + MAX_BILD + 10_000;
/// How many a day, besides those of one device.
pub const PER_PERSON: u32 = 10;
pub const PER_AKTION: u32 = 50;
const PAGE: u32 = 100;
const ARTEN: [&str; 2] = ["fehler", "idee"];

/// What was named has to be one of those there are.
fn one_of(key: &str, value: Option<&str>, known: &[&str]) -> Done<()> {
    match value {
        Some(v) if !known.contains(&v) => Err(fail(Code::InvalidRequest, format!("{key}: one of {}", known.join(", ")))),
        _ => Ok(()),
    }
}

/// A picture is a JPEG in base64 and nothing else: who reads the Meldung is shown it.
fn is_jpeg(bild: &str) -> bool {
    bild.starts_with("/9j/") && bild.trim_end_matches('=').bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
}

/// May the caller do this in the Aktion? Somebody who may not even enter it does not learn that it exists.
async fn allowed<D: Db>(c: &Ctx<'_, D>, action: Action, aktion_id: &str) -> Done<()> {
    c.me()?;
    let row = aktionen::get(c.db, aktion_id).await?.ok_or_else(|| fail(Code::NotFound, "not found"))?;
    c.allow(action, &Resource::aktion(&OrgId::new(&row.org_id), &AktionId::new(&row.id)))
}

/// `POST /v6/meldungen` `{id, aktion_id, art, text, version, geraet, written_at?, log?, bereich?, schwer?, bild?}`. The device chooses the id, so that sending it again after a lost
/// answer reports nothing twice.
pub async fn create<D: Db>(c: &Ctx<'_, D>) -> Done {
    let me = c.me()?;
    let body = c.body(MAX_BODY)?;
    let id = text(&body, "id", 80)?;
    if !super::route::is_id(&id) {
        return Err(fail(Code::InvalidRequest, "id: letters, digits and . _ : -"));
    }
    let art = text(&body, "art", 10)?;
    one_of("art", Some(&art), &ARTEN)?;
    let bereich = opt_text(&body, "bereich", 20)?;
    one_of("bereich", bereich.as_deref(), &BEREICHE)?;
    let schwer = match body.get("schwer") {
        None | Some(serde_json::Value::Null) => false,
        Some(v) => v.as_bool().ok_or_else(|| fail(Code::InvalidRequest, "schwer: true or false"))?,
    };
    let bild = opt_text(&body, "bild", MAX_BILD)?;
    if bild.as_ref().is_some_and(|b| !is_jpeg(b)) {
        return Err(fail(Code::InvalidRequest, "bild: a JPEG in base64"));
    }
    // who says where it hurts, or shows it, may leave it at that
    let words = match body.get("text").and_then(serde_json::Value::as_str) {
        Some("") if bereich.is_some() || bild.is_some() => String::new(),
        _ => text(&body, "text", MAX_TEXT)?,
    };
    let now = c.now();
    let row = MeldungRow {
        aktion_id: text(&body, "aktion_id", 80)?,
        at: now,
        // the clock of a device can be anything: later than now it cannot have been
        written_at: opt_int(&body, "written_at", 0, u64::MAX)?.unwrap_or(now).min(now),
        // only a fault can be serious
        schwer: schwer && art != "idee",
        bereich,
        art,
        text: words,
        version: text(&body, "version", 120)?,
        geraet: text(&body, "geraet", 120)?,
        done_at: None,
        rang: 0,
        id,
    };
    let log = opt_text(&body, "log", MAX_LOG)?;
    if log.as_ref().is_some_and(|l| l.len() > MAX_LOG) {
        return Err(fail(Code::InvalidRequest, "log too long"));
    }
    allowed(c, Action::Enter, &row.aktion_id).await?;
    meldungen::sweep(c.db, now).await?;
    match meldungen::get(c.db, &row.id, now).await? {
        Some(there) if there.aktion_id == row.aktion_id => {}
        Some(_) => return Err(fail(Code::Conflict, "this id is taken")),
        None => {
            let [device, person, aktion] = [&me.session.id, &me.person.id, &row.aktion_id].map(|whose| format!("{}|{whose}", meldungen::COUNTED));
            if !quota::take_all(c.db, &[(&device, PER_DEVICE), (&person, PER_PERSON), (&aktion, PER_AKTION)], now).await? {
                return Err(fail(Code::RateLimited, "enough reports for today"));
            }
            meldungen::insert(c.db, &row, log.as_deref(), bild.as_deref()).await?;
        }
    }
    Ok(Response::json(201, &json!({ "ok": true })))
}

/// Where a page of the list ends, and the next one begins: `<0 open and serious, 1 open, 2 done>.<at>.<id>`.
fn cursor(row: &MeldungRow) -> String {
    format!("{}.{}.{}", row.rang, row.at, row.id)
}

fn after(cursor: &str) -> Option<(u8, u64, &str)> {
    let (rang, rest) = cursor.split_once('.')?;
    let (at, id) = rest.split_once('.')?;
    let rang = rang.parse().ok().filter(|r| *r <= 2)?;
    Some((rang, at.parse().ok()?, id))
}

/// `GET /v6/meldungen?aktion=<id>&before=<next>&art=<art>&bereich=<bereich>`: the open and serious ones first, then the open, then the done ones,
/// each the newest first, without the logs. `next` continues with the same filters, if there are more.
pub async fn list<D: Db>(c: &Ctx<'_, D>) -> Done {
    let aktion = c.request.query("aktion").ok_or_else(|| fail(Code::InvalidRequest, "aktion missing"))?;
    allowed(c, Action::ManageAktion, &aktion).await?;
    let (art, bereich) = (c.request.query("art"), c.request.query("bereich"));
    one_of("art", art.as_deref(), &ARTEN)?;
    one_of("bereich", bereich.as_deref(), &BEREICHE)?;
    let before = c.request.query("before");
    let before = match before.as_deref() {
        None => None,
        Some(b) => Some(after(b).ok_or_else(|| fail(Code::InvalidRequest, "before: what `next` said"))?),
    };
    let filter = Filter { art: art.as_deref(), bereich: bereich.as_deref() };
    let rows = meldungen::of_aktion(c.db, &aktion, filter, before, PAGE, c.now()).await?;
    let next = rows.last().filter(|_| rows.len() == PAGE as usize).map(cursor);
    Ok(Response::json(200, &json!({ "meldungen": rows, "next": next })))
}

/// The Meldung, for who manages its Aktion.
async fn managed<D: Db>(c: &Ctx<'_, D>, id: &str) -> Done<MeldungRow> {
    c.me()?;
    let row = meldungen::get(c.db, id, c.now()).await?.ok_or_else(|| fail(Code::NotFound, "not found"))?;
    allowed(c, Action::ManageAktion, &row.aktion_id).await?;
    Ok(row)
}

/// `GET /v6/meldungen/:id`: one with its log and its picture.
pub async fn get<D: Db>(c: &Ctx<'_, D>, id: &str) -> Done {
    let row = managed(c, id).await?;
    let meldungen::Along { log, bild } = meldungen::along(c.db, id).await?;
    Ok(Response::json(200, &json!({ "meldung": row, "log": log, "bild": bild })))
}

/// `PATCH /v6/meldungen/:id` `{done}`: tick it off, or open it again.
pub async fn change<D: Db>(c: &Ctx<'_, D>, id: &str) -> Done {
    let body = c.body(200)?;
    let done = body.get("done").and_then(serde_json::Value::as_bool).ok_or_else(|| fail(Code::InvalidRequest, "done: true or false"))?;
    let mut row = managed(c, id).await?;
    row.done_at = done.then(|| row.done_at.unwrap_or(c.now()));
    meldungen::set_done(c.db, id, row.done_at).await?;
    Ok(Response::json(200, &json!({ "meldung": row })))
}
