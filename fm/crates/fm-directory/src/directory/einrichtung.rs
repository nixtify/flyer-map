//! Whether this deployment has been set up. The row in `einrichtung` lets only one of two setups at the same moment through (the primary key).
use fm_host::{
    db::{stmt, Db, DbError, Stmt},
    params,
};

/// An Organisation counts by itself: a Worker from before this table (after going back to an earlier version, or on the test link) makes one
/// without the row.
pub async fn done<D: Db>(db: &D) -> Result<bool, DbError> {
    Ok(db.first(&stmt("SELECT 1 FROM organisations UNION ALL SELECT 1 FROM einrichtung LIMIT 1", params![])).await?.is_some())
}

/// `only_one`: fails when it was set up before, and with it the whole batch ([`is_taken`]). Otherwise the first one stays noted.
pub fn mark_stmt(org_id: &str, now: u64, only_one: bool) -> Stmt {
    let or = if only_one { "" } else { "OR IGNORE " };
    stmt(format!("INSERT {or}INTO einrichtung (one, org_id, at) VALUES (1, ?, ?)"), params![org_id, now])
}

pub fn is_taken(e: &DbError) -> bool {
    e.message.contains("einrichtung.one")
}
