//! The caller of a request: the person behind the session token, and all their grants, loaded once.
use crate::{
    directory::{
        grants::{self, GrantRow},
        persons::{self, Person},
        sessions::{self, Session},
    },
    env::Env,
    error::Done,
};
use fm_host::{
    db::{decode, one, Db},
    http::request::Request,
};
use fm_identity::{token, AccessSet};

pub const COOKIE: &str = "__Host-fm";

pub struct Caller {
    pub person: Person,
    pub session: Session,
    pub access: AccessSet,
}

/// The token from the cookie, or from `Authorization: Bearer` (apps and tools that are not a browser).
pub fn token_of(request: &Request) -> Option<String> {
    request
        .cookie(COOKIE)
        .map(str::to_string)
        .or_else(|| request.header("authorization").and_then(|a| a.strip_prefix("Bearer ")).map(|t| t.trim().to_string()))
        .filter(|t| token::looks_like_token(t))
}

/// `__Host-fm=…; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=…`
pub fn cookie(token: &str, max_age_seconds: u64) -> String {
    format!("{COOKIE}={token}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={max_age_seconds}")
}

pub fn clearing_cookie() -> String {
    format!("{COOKIE}=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0")
}

/// All live grants of a person as the rights code takes them. Rows that are not grants (hand-edited) are skipped, never widened.
pub async fn access_of<D: Db>(db: &D, person_id: &str, now: u64) -> Done<AccessSet> {
    Ok(access(&decode(db.all(&grants::live_stmt(person_id, now)).await?)?))
}

pub(super) fn access(rows: &[GrantRow]) -> AccessSet {
    AccessSet::new(rows.iter().filter_map(GrantRow::grant).collect())
}

/// `None` without a valid session (no token, unknown, revoked, expired, person disabled). Keeps the session alive while it is used.
pub async fn resolve<D: Db>(db: &D, env: &Env, request: &Request) -> Done<Option<Caller>> {
    let Some(token) = token_of(request) else { return Ok(None) };
    let now = env.now();
    let hash = token::hash_token(&token);
    // every request asks this first, so all of it is one trip
    let [session, person, grants] =
        db.read([sessions::live_by_token_stmt(&hash, now), persons::by_token_stmt(&hash), grants::live_by_token_stmt(&hash, now)]).await?;
    let (Some(session), Some(person)) = (one::<Session>(session)?, one::<Person>(person)?) else { return Ok(None) };
    sessions::touch(db, &session, now, env.config.session_days * 86_400_000).await?;
    Ok(Some(Caller { person, session, access: access(&decode(grants)?) }))
}
