//! What people may do, and where (see `fm-identity`). A grant is revoked, never deleted: the audit log refers to it.
use super::invites::InviteRow;
use fm_host::{
    db::{decode, stmt, Db, DbError, Param, Stmt},
    params,
};
use fm_identity::{Capability, Grant, Role, Scope};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantRow {
    pub id: String,
    pub person_id: String,
    pub role: String,
    pub scope_kind: String,
    pub org_id: String,
    pub aktion_id: Option<String>,
    pub gruppe_id: Option<String>,
    pub gebiet_id: Option<String>,
    pub not_after: Option<u64>,
    pub created_by: Option<String>,
    pub created_at: u64,
    pub revoked_at: Option<u64>,
    pub invite_id: Option<String>,
    pub plus: String,
    pub minus: String,
    pub lauf_id: Option<String>,
}

const COLUMNS: &str =
    "id, person_id, role, scope_kind, org_id, aktion_id, gruppe_id, gebiet_id, not_after, created_by, created_at, revoked_at, invite_id, plus, minus, lauf_id";

const LIVE: &str = "revoked_at IS NULL AND (not_after IS NULL OR not_after > ?) ORDER BY created_at, id";

/// Capabilities as they are stored: their names, separated by spaces.
pub fn names(capabilities: &[Capability]) -> String {
    capabilities.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(" ")
}

/// `None` when one of them is not a capability.
pub fn capabilities(names: &str) -> Option<Vec<Capability>> {
    names.split_whitespace().map(Capability::parse).collect()
}

impl GrantRow {
    /// The grant as the rights code sees it; `None` for a row that is not one (a role, scope or capability that does not exist).
    pub fn grant(&self) -> Option<Grant> {
        let scope = Scope::from_columns(
            &self.scope_kind,
            &self.org_id,
            self.aktion_id.as_deref(),
            self.gruppe_id.as_deref(),
            self.gebiet_id.as_deref(),
            self.lauf_id.as_deref(),
        )?;
        Some(Grant { role: Role::parse(&self.role)?, scope, not_after: self.not_after, plus: capabilities(&self.plus)?, minus: capabilities(&self.minus)? })
    }
}

/// The statement that writes a grant (used alone, or inside a larger batch). With the invitation it came by, only while that has the code it was read
/// with: somebody may have renewed it since.
pub fn insert_stmt(id: &str, person_id: &str, grant: &Grant, created_by: Option<&str>, invite: Option<&InviteRow>, now: u64) -> Stmt {
    let c = grant.scope.columns();
    let sql = "INSERT INTO grants (id, person_id, role, scope_kind, org_id, aktion_id, gruppe_id, gebiet_id, not_after, created_by, created_at, invite_id, plus, minus, lauf_id)
        SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE ? IS NULL OR EXISTS (SELECT 1 FROM invites WHERE id = ? AND code_hash = ?)";
    let (invite_id, code_hash) = (invite.map(|i| i.id.clone()), invite.map(|i| i.code_hash.clone()));
    stmt(
        sql,
        params![
            id,
            person_id,
            grant.role.as_str(),
            c.kind,
            c.org,
            c.aktion,
            c.gruppe,
            c.gebiet,
            grant.not_after,
            created_by.map(str::to_string),
            now,
            invite_id.clone(),
            names(&grant.plus),
            names(&grant.minus),
            c.lauf,
            invite_id.clone(),
            invite_id,
            code_hash
        ],
    )
}

pub async fn insert<D: Db>(db: &D, id: &str, person_id: &str, grant: &Grant, created_by: Option<&str>, now: u64) -> Result<(), DbError> {
    db.batch(&[insert_stmt(id, person_id, grant, created_by, None, now)]).await.map(|_| ())
}

/// The rows of a person that count now (not revoked, not expired).
pub fn live_stmt(person_id: &str, now: u64) -> Stmt {
    stmt(format!("SELECT {COLUMNS} FROM grants WHERE person_id = ? AND {LIVE}"), params![person_id, now])
}

/// [`live_stmt`] for the person behind a session token.
pub fn live_by_token_stmt(token_hash: &str, now: u64) -> Stmt {
    let sql = format!("SELECT {COLUMNS} FROM grants WHERE person_id = (SELECT person_id FROM sessions WHERE token_hash = ?) AND {LIVE}");
    stmt(sql, params![token_hash, now])
}

/// [`live_stmt`] in one Organisation, for the people behind these sessions (a JSON list of ids). `+org_id` keeps it from the index over the
/// Organisation: that one would read every grant there ever was, once a minute.
pub fn live_among_stmt(sessions: &str, org_id: &str, now: u64) -> Stmt {
    let sql = format!(
        "SELECT {COLUMNS} FROM grants WHERE person_id IN (SELECT person_id FROM sessions WHERE id IN (SELECT value FROM json_each(?))) AND +org_id = ? AND {LIVE}"
    );
    stmt(sql, params![sessions, org_id, now])
}

/// Everybody who holds a live grant in an Aktion (for the list of people), with who they are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    #[serde(flatten)]
    pub grant: GrantRow,
    pub display_name: String,
    pub kind: String,
    /// When a device of theirs last called the directory: opened the app, came back online, loaded something. What goes through an open live connection
    /// does not count. `None` when none is signed in any more.
    pub last_seen_at: Option<u64>,
}

pub async fn members_of_aktion<D: Db>(db: &D, org_id: &str, aktion_id: &str, now: u64) -> Result<Vec<Member>, DbError> {
    let sql = "SELECT g.id, g.person_id, g.role, g.scope_kind, g.org_id, g.aktion_id, g.gruppe_id, g.gebiet_id, g.not_after, g.created_by, g.created_at, g.revoked_at, g.invite_id, g.plus, g.minus, g.lauf_id, p.display_name, p.kind,
            (SELECT MAX(s.last_seen_at) FROM sessions s WHERE s.person_id = g.person_id AND s.revoked_at IS NULL AND s.expires_at > ?) AS last_seen_at
       FROM grants g JOIN persons p ON p.id = g.person_id
      WHERE g.org_id = ? AND g.revoked_at IS NULL AND (g.not_after IS NULL OR g.not_after > ?) AND p.disabled_at IS NULL
        AND (g.scope_kind = 'organisation' OR g.aktion_id = ?)
      ORDER BY g.created_at, g.id";
    decode(db.all(&stmt(sql, params![now, org_id, now, aktion_id])).await?)
}

pub async fn get<D: Db>(db: &D, id: &str) -> Result<Option<GrantRow>, DbError> {
    fm_host::db::decode_one(db.first(&stmt(format!("SELECT {COLUMNS} FROM grants WHERE id = ?"), params![id])).await?)
}

/// Ends a grant. `false`: it had ended already, or it is the last owner's. That is asked in the same statement, so that two owners who remove each
/// other in one moment do not leave an Organisation to nobody.
pub async fn revoke<D: Db>(db: &D, id: &str, now: u64) -> Result<bool, DbError> {
    let sql = "UPDATE grants SET revoked_at = ? WHERE id = ? AND revoked_at IS NULL AND (role <> 'owner' OR EXISTS (
        SELECT 1 FROM grants o JOIN persons p ON p.id = o.person_id
         WHERE o.org_id = grants.org_id AND o.role = 'owner' AND o.scope_kind = 'organisation' AND o.id <> grants.id
           AND o.revoked_at IS NULL AND (o.not_after IS NULL OR o.not_after > ?) AND p.disabled_at IS NULL))";
    Ok(db.batch(&[stmt(sql, params![now, id, now])]).await?.first() == Some(&1))
}

/// What the grant adds to its role and takes from it, and until when it holds. `false`: it has ended meanwhile.
pub async fn change<D: Db>(db: &D, id: &str, to: &Grant) -> Result<bool, DbError> {
    let sql = "UPDATE grants SET plus = ?, minus = ?, not_after = ? WHERE id = ? AND revoked_at IS NULL";
    Ok(db.batch(&[stmt(sql, params![names(&to.plus), names(&to.minus), to.not_after, id])]).await?.first() == Some(&1))
}

/// Whoever came to exactly this place in this role by an invitation, and is still there, except `keep`.
pub struct Joined<'a> {
    pub scope: &'a Scope,
    pub role: Role,
    pub keep: &'a str,
    pub now: u64,
}

impl Joined<'_> {
    const WHERE: &'static str = "org_id = ? AND aktion_id IS ? AND scope_kind = ? AND gruppe_id IS ? AND gebiet_id IS ? AND lauf_id IS ? AND role = ? AND person_id <> ? AND invite_id IS NOT NULL AND revoked_at IS NULL AND (not_after IS NULL OR not_after > ?)";

    fn params(&self) -> Vec<Param> {
        let c = self.scope.columns();
        params![c.org, c.aktion, c.kind, c.gruppe, c.gebiet, c.lauf, self.role.as_str(), self.keep, self.now]
    }
}

pub async fn joined<D: Db>(db: &D, who: &Joined<'_>) -> Result<Vec<String>, DbError> {
    #[derive(Deserialize)]
    struct Whose {
        person_id: String,
    }
    let sql = format!("SELECT DISTINCT person_id FROM grants WHERE {}", Joined::WHERE);
    let whose: Vec<Whose> = decode(db.all(&stmt(sql, who.params())).await?)?;
    Ok(whose.into_iter().map(|w| w.person_id).collect())
}

/// Ends their grants, if the invitation has got the code of `renewed`.
pub fn revoke_joined_stmt(who: &Joined<'_>, renewed: &InviteRow) -> Stmt {
    let sql = format!("UPDATE grants SET revoked_at = ? WHERE {} AND EXISTS (SELECT 1 FROM invites WHERE id = ? AND code_hash = ?)", Joined::WHERE);
    let mut p = params![who.now];
    p.extend(who.params());
    p.extend(params![renewed.id.as_str(), renewed.code_hash.as_str()]);
    stmt(sql, p)
}
