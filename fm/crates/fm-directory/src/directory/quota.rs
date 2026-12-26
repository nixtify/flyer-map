//! What a person or an Organisation has used of a day.
use fm_host::{
    db::{stmt, Db, DbError, Stmt},
    params,
};

const DAY_MS: u64 = 86_400_000;

/// Take one of `most` for today. `false`: they are used up, and this key stays as it is.
pub async fn take<D: Db>(db: &D, key: &str, most: u32, now: u64) -> Result<bool, DbError> {
    take_all(db, &[(key, most)], now).await
}

/// [`take`] for each key in turn, in one trip. `false`: one is used up; that one and the ones after it stay as they are.
pub async fn take_all<D: Db>(db: &D, keys: &[(&str, u32)], now: u64) -> Result<bool, DbError> {
    let day = now / DAY_MS;
    let old = "DELETE FROM quota WHERE key = ? AND day < ?";
    // `changes()` is what the statement before changed: after a refusal nothing further is counted
    let counts = keys.iter().enumerate().map(|(i, &(key, most))| {
        let room = if i == 0 { "true" } else { "changes() > 0" };
        let sql = format!("INSERT INTO quota (key, day, used) SELECT ?, ?, 1 WHERE {room} ON CONFLICT(key, day) DO UPDATE SET used = used + 1 WHERE used < ?");
        stmt(sql, params![key, day, most])
    });
    // the deletes come last, so that they do not get between two counts
    let statements: Vec<_> = counts.chain(keys.iter().map(|&(key, _)| stmt(old, params![key, day]))).collect();
    let changed = db.batch(&statements).await?;
    Ok(changed.iter().take(keys.len()).all(|&n| n == 1))
}

/// Forget what was counted under `<kind>|…` on earlier days: for counts that would tell afterwards who did something.
pub fn forget_earlier(kind: &str, now: u64) -> Stmt {
    // `}` follows `|`: the range holds every key of this kind and no other, and reading it needs the primary key only
    stmt("DELETE FROM quota WHERE key >= ? AND key < ? AND day < ?", params![format!("{kind}|"), format!("{kind}}}"), now / DAY_MS])
}
