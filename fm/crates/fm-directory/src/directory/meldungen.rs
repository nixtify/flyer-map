//! What people report from the app, and the log of their device that came with it.
use super::quota;
use fm_host::{
    db::{decode, decode_one, stmt, Db, DbError},
    params,
};
use serde::{Deserialize, Deserializer, Serialize};

/// How long a Meldung is kept.
pub const KEPT_MS: u64 = 90 * 86_400_000;
/// So many of the newest Meldungen of an Aktion keep their log; an older one keeps its text only.
pub const LOGS: u32 = 200;
/// And so many of all Aktionen together. With the largest logs that is 200 MB of the 500 MB a free D1 holds, and signing in needs the same D1.
pub const LOGS_OF_ALL: u32 = 1_000;
/// The same for the pictures: with the largest that is 90 MB for all.
pub const BILDER: u32 = 60;
pub const BILDER_OF_ALL: u32 = 300;
/// So many whose time is over are deleted when somebody signs in: they do not pay for all of them after a long pause.
const SWEPT: u32 = 100;
/// So many at once, and so often, by the clock.
const SWEPT_DAILY: (u32, u32) = (500, 10);
/// The kind under which [`quota`] counts them.
pub const COUNTED: &str = "meldung";

/// A Meldung without its log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeldungRow {
    pub id: String,
    pub aktion_id: String,
    pub at: u64,
    pub written_at: u64,
    pub art: String,
    pub text: String,
    pub version: String,
    pub geraet: String,
    pub done_at: Option<u64>,
    pub bereich: Option<String>,
    #[serde(deserialize_with = "flag")]
    pub schwer: bool,
    /// Its place in the list: the database works it out, nobody writes or is told it.
    #[serde(default, skip_serializing)]
    pub rang: u8,
}

/// SQLite has no truth values, it says 0 or 1.
fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    u8::deserialize(d).map(|n| n != 0)
}

/// Which Meldungen of the list are asked for; `None` is all of them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter<'a> {
    pub art: Option<&'a str>,
    pub bereich: Option<&'a str>,
}

const COLUMNS: &str = "id, aktion_id, at, written_at, art, text, version, geraet, done_at, bereich, schwer, rang";

/// By `rowid`, not `id`: this order is the one of the index, so it reads as many rows as keep a log and not the whole table.
pub const BARE_OF_ALL: &str = "UPDATE meldungen SET log = NULL WHERE id = (SELECT id FROM meldungen ORDER BY at DESC, rowid DESC LIMIT 1 OFFSET ?)";

/// Nothing changes when a Meldung with this id is there already.
pub async fn insert<D: Db>(db: &D, row: &MeldungRow, log: Option<&str>, bild: Option<&str>) -> Result<(), DbError> {
    let sql =
        "INSERT INTO meldungen (id, aktion_id, at, written_at, art, text, version, geraet, log, bereich, schwer) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO NOTHING";
    let p = params![
        row.id.as_str(),
        row.aktion_id.as_str(),
        row.at,
        row.written_at,
        row.art.as_str(),
        row.text.as_str(),
        row.version.as_str(),
        row.geraet.as_str(),
        log,
        row.bereich.as_deref(),
        row.schwer
    ];
    let bare = "UPDATE meldungen SET log = NULL WHERE id = (SELECT id FROM meldungen WHERE aktion_id = ? ORDER BY at DESC, rowid DESC LIMIT 1 OFFSET ?)";
    let mut all = vec![stmt(sql, p), stmt(bare, params![row.aktion_id.as_str(), LOGS]), stmt(BARE_OF_ALL, params![LOGS_OF_ALL])];
    if let Some(bild) = bild {
        let sql = "INSERT INTO meldung_bilder (meldung_id, aktion_id, at, bild) VALUES (?, ?, ?, ?) ON CONFLICT(meldung_id) DO NOTHING";
        let of_aktion = "DELETE FROM meldung_bilder WHERE meldung_id = (SELECT meldung_id FROM meldung_bilder WHERE aktion_id = ? ORDER BY at DESC, rowid DESC LIMIT 1 OFFSET ?)";
        let of_all = "DELETE FROM meldung_bilder WHERE meldung_id = (SELECT meldung_id FROM meldung_bilder ORDER BY at DESC, rowid DESC LIMIT 1 OFFSET ?)";
        all.push(stmt(sql, params![row.id.as_str(), row.aktion_id.as_str(), row.at, bild]));
        all.push(stmt(of_aktion, params![row.aktion_id.as_str(), BILDER]));
        all.push(stmt(of_all, params![BILDER_OF_ALL]));
    }
    db.batch(&all).await.map(|_| ())
}

/// `None` also for one whose time is over.
pub async fn get<D: Db>(db: &D, id: &str, now: u64) -> Result<Option<MeldungRow>, DbError> {
    let sql = format!("SELECT {COLUMNS} FROM meldungen WHERE id = ? AND at >= ?");
    decode_one(db.first(&stmt(sql, params![id, now.saturating_sub(KEPT_MS)])).await?)
}

/// What came along with one: its log and its picture. One trip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Along {
    pub log: Option<String>,
    pub bild: Option<String>,
}

pub async fn along<D: Db>(db: &D, id: &str) -> Result<Along, DbError> {
    #[derive(Deserialize)]
    struct L {
        log: Option<String>,
    }
    #[derive(Deserialize)]
    struct B {
        bild: String,
    }
    let log = stmt("SELECT log FROM meldungen WHERE id = ?", params![id]);
    let bild = stmt("SELECT bild FROM meldung_bilder WHERE meldung_id = ?", params![id]);
    let [log, bild] = db.read([log, bild]).await?;
    Ok(Along { log: decode::<L>(log)?.pop().and_then(|l| l.log), bild: decode::<B>(bild)?.pop().map(|b| b.bild) })
}

/// A page of the list of an Aktion, from the place `(rang, at, id)` on. The `+` keeps SQLite on the index of the order: through the one of
/// `at` it would sort every Meldung of the Aktion for each page.
pub const PAGE: &str = "FROM meldungen WHERE aktion_id = ? AND +at >= ? AND (rang > ? OR (rang = ? AND (at < ? OR (at = ? AND id < ?)))) \
     AND (? IS NULL OR art = ?) AND (? IS NULL OR bereich = ?) ORDER BY rang, at DESC, id DESC LIMIT ?";

/// The open and serious ones first, then the open, then the done ones, each the newest first; `before` is the rank, time and id of the last one seen.
pub async fn of_aktion<D: Db>(
    db: &D,
    aktion_id: &str,
    filter: Filter<'_>,
    before: Option<(u8, u64, &str)>,
    limit: u32,
    now: u64,
) -> Result<Vec<MeldungRow>, DbError> {
    let (rang, at, id) = before.unwrap_or((0, u64::MAX >> 1, ""));
    let rang = u32::from(rang);
    let Filter { art, bereich } = filter;
    let p = params![aktion_id, now.saturating_sub(KEPT_MS), rang, rang, at, at, id, art, art, bereich, bereich, limit];
    decode(db.all(&stmt(format!("SELECT {COLUMNS} {PAGE}"), p)).await?)
}

pub async fn set_done<D: Db>(db: &D, id: &str, done_at: Option<u64>) -> Result<(), DbError> {
    db.batch(&[stmt("UPDATE meldungen SET done_at = ? WHERE id = ?", params![done_at, id])]).await.map(|_| ())
}

/// Delete those whose time is over, and the counts of earlier days: with the day of a Meldung they would tell who reported it.
pub async fn sweep<D: Db>(db: &D, now: u64) -> Result<(), DbError> {
    delete_over(db, now, SWEPT).await.map(|_| ())
}

/// [`sweep`] until nothing is left that is over; how many went. What is more than a day can take goes with the next one.
pub async fn sweep_all<D: Db>(db: &D, now: u64) -> Result<u64, DbError> {
    let (at_once, times) = SWEPT_DAILY;
    let mut gone = 0;
    for _ in 0..times {
        let n = delete_over(db, now, at_once).await?;
        gone += n;
        if n < u64::from(at_once) {
            break;
        }
    }
    Ok(gone)
}

async fn delete_over<D: Db>(db: &D, now: u64, most: u32) -> Result<u64, DbError> {
    let over = "DELETE FROM meldungen WHERE id IN (SELECT id FROM meldungen WHERE at < ? ORDER BY at LIMIT ?)";
    // (all of them at once, there are few: none outlives its Meldung)
    let bilder = "DELETE FROM meldung_bilder WHERE at < ?";
    let before = now.saturating_sub(KEPT_MS);
    let done = db.batch(&[stmt(over, params![before, most]), stmt(bilder, params![before]), quota::forget_earlier(COUNTED, now)]).await?;
    Ok(done.first().copied().unwrap_or(0))
}
