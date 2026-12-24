//! What a person or an Organisation has used of a day.
use fm_host::{
    db::{stmt, Db, DbError, Stmt},
    params,
};

const DAY_MS: u64 = 86_400_000;

/// Take one of `most` for today. `false`: they are used up, and this key stays as it is.
pub async fn take<D: Db>(db: &D, key: &str, most: u32, now: u64) -> Result<bool, DbError> {
    let day = now / DAY_MS;
    let sql = "INSERT INTO quota (key, day, used) VALUES (?, ?, 1) ON CONFLICT(key, day) DO UPDATE SET used = used + 1 WHERE used < ?";
    let old = "DELETE FROM quota WHERE key = ? AND day < ?";
    let changed = db.batch(&[stmt(sql, params![key, day, most]), stmt(old, params![key, day])]).await?;
    Ok(changed.first() == Some(&1))
}

/// Forget what was counted under `<kind>|…` on earlier days: for counts that would tell afterwards who did something.
pub fn forget_earlier(kind: &str, now: u64) -> Stmt {
    // `}` follows `|`: the range holds every key of this kind and no other, and reading it needs the primary key only
    stmt("DELETE FROM quota WHERE key >= ? AND key < ? AND day < ?", params![format!("{kind}|"), format!("{kind}}}"), now / DAY_MS])
}
