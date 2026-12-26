//! Invitations. The code is not stored, only its hash (but for the Abhol-Link, whose code is kept sealed); redeeming is one
//! guarded update, so two devices cannot use the last place together.
use super::grants::capabilities;
use fm_host::{
    db::{decode, decode_one, stmt, Db, DbError, Param, Stmt},
    params,
};
use fm_identity::{invite::Invite, Role, Scope};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteRow {
    pub id: String,
    pub code_hash: String,
    pub role: String,
    pub scope_kind: String,
    pub org_id: String,
    pub aktion_id: Option<String>,
    pub gruppe_id: Option<String>,
    pub gebiet_id: Option<String>,
    pub max_uses: Option<u32>,
    pub uses: u32,
    pub not_after: Option<u64>,
    pub grant_ttl_ms: Option<u64>,
    pub label: String,
    pub created_by: String,
    pub created_at: u64,
    pub revoked_at: Option<u64>,
    pub plus: String,
    pub minus: String,
    pub lauf_id: Option<String>,
    /// The code of the Abhol-Link of an Aktion, sealed (`seal.rs`): that one is shown again.
    pub code_sealed: Option<String>,
}

const COLUMNS: &str = "id, code_hash, role, scope_kind, org_id, aktion_id, gruppe_id, gebiet_id, max_uses, uses, not_after, grant_ttl_ms, label, created_by, created_at, revoked_at, plus, minus, lauf_id, code_sealed";

impl InviteRow {
    pub fn invite(&self) -> Option<Invite> {
        let scope = Scope::from_columns(
            &self.scope_kind,
            &self.org_id,
            self.aktion_id.as_deref(),
            self.gruppe_id.as_deref(),
            self.gebiet_id.as_deref(),
            self.lauf_id.as_deref(),
        )?;
        Some(Invite {
            role: Role::parse(&self.role)?,
            scope,
            max_uses: self.max_uses,
            uses: self.uses,
            not_after: self.not_after,
            grant_ttl_ms: self.grant_ttl_ms,
            revoked: self.revoked_at.is_some(),
            plus: capabilities(&self.plus)?,
            minus: capabilities(&self.minus)?,
        })
    }
}

/// The one INSERT of an invitation: stored if `condition` holds, whose placeholders take `more`.
fn insert_if_stmt(row: &InviteRow, condition: &str, more: Vec<Param>) -> Stmt {
    let sql = format!("INSERT INTO invites (id, code_hash, role, scope_kind, org_id, aktion_id, gruppe_id, gebiet_id, max_uses, uses, not_after, grant_ttl_ms, label, created_by, created_at, plus, minus, lauf_id, code_sealed) SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE {condition}");
    let mut p = params![
        row.id.as_str(),
        row.code_hash.as_str(),
        row.role.as_str(),
        row.scope_kind.as_str(),
        row.org_id.as_str(),
        row.aktion_id.clone(),
        row.gruppe_id.clone(),
        row.gebiet_id.clone(),
        row.max_uses,
        row.not_after,
        row.grant_ttl_ms,
        row.label.as_str(),
        row.created_by.as_str(),
        row.created_at,
        row.plus.as_str(),
        row.minus.as_str(),
        row.lauf_id.clone(),
        row.code_sealed.clone()
    ];
    p.extend(more);
    stmt(sql, p)
}

/// The statement that stores an invitation (so it can be part of a larger batch).
pub fn insert_stmt(row: &InviteRow) -> Stmt {
    insert_if_stmt(row, "true", Vec::new())
}

/// Stores `row` as the Abhol-Link of its Aktion, unless another one is there. The `stale` ones give up their sealed code first (they are not
/// withdrawn). One batch, so of two requests at once one wins. `true`: it was this one.
pub async fn insert_abhollink<D: Db>(db: &D, row: &InviteRow, stale: &[String]) -> Result<bool, DbError> {
    let mut batch: Vec<Stmt> = stale.iter().map(|id| stmt("UPDATE invites SET code_sealed = NULL WHERE id = ?", params![id])).collect();
    let none_yet = "NOT EXISTS (SELECT 1 FROM invites WHERE org_id = ? AND aktion_id = ? AND code_sealed IS NOT NULL)";
    batch.push(insert_if_stmt(row, none_yet, params![row.org_id.as_str(), row.aktion_id.clone()]));
    Ok(db.batch(&batch).await?.last() == Some(&1))
}

pub async fn by_code_hash<D: Db>(db: &D, hash: &str) -> Result<Option<InviteRow>, DbError> {
    decode_one(db.first(&stmt(format!("SELECT {COLUMNS} FROM invites WHERE code_hash = ?"), params![hash])).await?)
}

pub async fn get<D: Db>(db: &D, id: &str) -> Result<Option<InviteRow>, DbError> {
    decode_one(db.first(&stmt(format!("SELECT {COLUMNS} FROM invites WHERE id = ?"), params![id])).await?)
}

/// Takes one place of the invitation. `false` when it was used up, revoked, expired or given another code in the meantime.
pub async fn take_place<D: Db>(db: &D, row: &InviteRow, now: u64) -> Result<bool, DbError> {
    let sql = "UPDATE invites SET uses = uses + 1 WHERE id = ? AND code_hash = ? AND revoked_at IS NULL AND (max_uses IS NULL OR uses < max_uses) AND (not_after IS NULL OR not_after > ?)";
    Ok(db.batch(&[stmt(sql, params![row.id.as_str(), row.code_hash.as_str(), now])]).await?.first() == Some(&1))
}

/// The invitations of an Aktion (live ones first).
pub async fn of_aktion<D: Db>(db: &D, org_id: &str, aktion_id: &str) -> Result<Vec<InviteRow>, DbError> {
    let sql = format!("SELECT {COLUMNS} FROM invites WHERE org_id = ? AND aktion_id = ? ORDER BY revoked_at IS NOT NULL, created_at DESC, id");
    decode(db.all(&stmt(sql, params![org_id, aktion_id])).await?)
}

/// Change what an open invitation says and how long and how often it holds. `false`: it was withdrawn or renewed meanwhile.
pub async fn change<D: Db>(db: &D, row: &InviteRow, label: &str, not_after: Option<u64>, max_uses: Option<u32>) -> Result<bool, DbError> {
    let sql = "UPDATE invites SET label = ?, not_after = ?, max_uses = ? WHERE id = ? AND code_hash = ? AND revoked_at IS NULL";
    Ok(db.batch(&[stmt(sql, params![label, not_after, max_uses, row.id.as_str(), row.code_hash.as_str()])]).await?.first() == Some(&1))
}

/// Gives an invitation another code, and with it a new maker and new places. Changes no row when it was withdrawn, or renewed by somebody else meanwhile.
/// One that gave up its sealed code meanwhile does not get it back: another link of the Aktion may have taken its place.
pub fn renew_stmt(old_hash: &str, to: &InviteRow) -> Stmt {
    let sql = "UPDATE invites SET code_hash = ?, uses = 0, not_after = ?, created_by = ?, created_at = ?, code_sealed = CASE WHEN code_sealed IS NULL THEN NULL ELSE ? END WHERE id = ? AND code_hash = ? AND revoked_at IS NULL";
    let p = params![to.code_hash.as_str(), to.not_after, to.created_by.as_str(), to.created_at, to.code_sealed.clone(), to.id.as_str(), old_hash];
    stmt(sql, p)
}

pub async fn revoke<D: Db>(db: &D, id: &str, now: u64) -> Result<bool, DbError> {
    Ok(db.batch(&[stmt("UPDATE invites SET revoked_at = ?, code_sealed = NULL WHERE id = ? AND revoked_at IS NULL", params![now, id])]).await?.first()
        == Some(&1))
}
