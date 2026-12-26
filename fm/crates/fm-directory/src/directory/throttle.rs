//! Brute-force brake: too many failures within a window lock a key (a hashed address, a sign-in name, an invitation prefix) for a while.
use fm_host::{
    db::{stmt, Db, DbError, Param, Stmt},
    params,
};

pub const WINDOW_MS: u64 = 10 * 60_000;
pub const LOCK_MS: u64 = 10 * 60_000;
// so the window is over when the lock is, and one more mistake counts as the first
const _: () = assert!(LOCK_MS >= WINDOW_MS);

/// Counts one attempt on every key (with how many each allows), all in one step, before anybody looks whether it is right: however many come at
/// the same moment, no more get through than are allowed. The `most`th within the window locks its key. `false`: one of them was locked, and
/// nothing is counted.
pub async fn take<D: Db>(db: &D, keys: &[(&str, u32)], now: u64) -> Result<bool, DbError> {
    let marks = vec!["?"; keys.len()].join(", ");
    let rows = vec!["SELECT ? AS key"; keys.len()].join(" UNION ALL ");
    let fresh = "throttle.window_start + ? < excluded.window_start";
    let count = format!(
        "INSERT INTO throttle (key, failures, window_start) SELECT key, 1, ? FROM ({rows})
          WHERE NOT EXISTS (SELECT 1 FROM throttle WHERE key IN ({marks}) AND locked_until > ?)
         ON CONFLICT(key) DO UPDATE SET
           failures = CASE WHEN {fresh} THEN 1 ELSE failures + 1 END,
           window_start = CASE WHEN {fresh} THEN excluded.window_start ELSE window_start END"
    );
    let names = || keys.iter().map(|(key, _)| Param::from(*key));
    let params = [now.into()].into_iter().chain(names()).chain(names()).chain([now.into(), WINDOW_MS.into(), WINDOW_MS.into()]);
    let mut batch = vec![stmt(count, params.collect())];
    let lock = "UPDATE throttle SET locked_until = ? WHERE key = ? AND failures >= ? AND window_start + ? >= ? AND (locked_until IS NULL OR locked_until <= ?)";
    batch.extend(keys.iter().map(|(key, most)| stmt(lock, params![now + LOCK_MS, *key, *most, WINDOW_MS, now, now])));
    Ok(db.batch(&batch).await?.first().is_some_and(|counted| *counted > 0))
}

/// An attempt that was no failure after all does not count, nor does a lock it brought about. When a new window has begun since it was `taken`,
/// there is nothing to give back.
pub fn give_back_stmt(key: &str, most: u32, taken: u64) -> Stmt {
    let sql = "UPDATE throttle SET failures = failures - 1, locked_until = CASE WHEN failures <= ? THEN NULL ELSE locked_until END
        WHERE key = ? AND failures > 0 AND window_start <= ?";
    stmt(sql, params![most, key, taken])
}

/// Forget every key that neither counts nor locks any more.
pub fn sweep_stmt(now: u64) -> Stmt {
    let sql = "DELETE FROM throttle WHERE failures = 0 OR (window_start < ? AND (locked_until IS NULL OR locked_until < ?))";
    stmt(sql, params![now.saturating_sub(WINDOW_MS), now])
}

pub fn clear_stmt(key: &str) -> Stmt {
    stmt("DELETE FROM throttle WHERE key = ?", params![key])
}
