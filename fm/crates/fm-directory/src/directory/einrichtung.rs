//! Whether this deployment has been set up: one row, made together with the first Organisation. There is no second one (the primary key).
use fm_host::{
    db::{stmt, Db, DbError, Stmt},
    params,
};

pub async fn done<D: Db>(db: &D) -> Result<bool, DbError> {
    Ok(db.first(&stmt("SELECT one FROM einrichtung", params![])).await?.is_some())
}

/// `only_one`: fails when it was set up before, and with it the whole batch ([`is_taken`]). Otherwise the first one stays noted.
pub fn mark_stmt(org_id: &str, now: u64, only_one: bool) -> Stmt {
    let or = if only_one { "" } else { "OR IGNORE " };
    stmt(format!("INSERT {or}INTO einrichtung (one, org_id, at) VALUES (1, ?, ?)"), params![org_id, now])
}

pub fn is_taken(e: &DbError) -> bool {
    e.message.contains("einrichtung.one")
}
