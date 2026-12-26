//! Brute-force brake: too many failures within a window lock a key (a hashed address, a sign-in name, an invitation prefix) for a while.
use fm_host::{
    db::{stmt, Db, DbError, Param, Stmt},
    params,
};

pub const WINDOW_MS: u64 = 10 * 60_000;
pub const LOCK_MS: u64 = 10 * 60_000;
// so the window is over when the lock is, and one more mistake counts as the first
const _: () = assert!(LOCK_MS >= WINDOW_MS);

/// Whether any of the keys is locked.
pub async fn locked<D: Db>(db: &D, keys: &[&str], now: u64) -> Result<bool, DbError> {
    let marks = vec!["?"; keys.len()].join(", ");
    let sql = format!("SELECT 1 FROM throttle WHERE key IN ({marks}) AND locked_until > ? LIMIT 1");
    let params = keys.iter().map(|k| Param::from(*k)).chain([now.into()]).collect();
    Ok(db.first(&stmt(sql, params)).await?.is_some())
}

/// One failed attempt, counted atomically; the `most`th within the window locks the key.
pub fn failed_stmt(key: &str, most: u32, now: u64) -> Stmt {
    let fresh = "window_start + ? < ?";
    let sql = format!(
        "INSERT INTO throttle (key, failures, window_start) VALUES (?, 1, ?)
         ON CONFLICT(key) DO UPDATE SET
           locked_until = CASE WHEN (CASE WHEN {fresh} THEN 1 ELSE failures + 1 END) >= ? THEN ? ELSE locked_until END,
           failures = CASE WHEN {fresh} THEN 1 ELSE failures + 1 END,
           window_start = CASE WHEN {fresh} THEN ? ELSE window_start END"
    );
    let p = params![key, now, WINDOW_MS, now, most, now + LOCK_MS, WINDOW_MS, now, WINDOW_MS, now, now];
    stmt(sql, p)
}

/// Forget every key that neither counts nor locks any more.
pub fn sweep_stmt(now: u64) -> Stmt {
    let sql = "DELETE FROM throttle WHERE window_start < ? AND (locked_until IS NULL OR locked_until < ?)";
    stmt(sql, params![now.saturating_sub(WINDOW_MS), now])
}

pub fn clear_stmt(key: &str) -> Stmt {
    stmt("DELETE FROM throttle WHERE key = ?", params![key])
}
