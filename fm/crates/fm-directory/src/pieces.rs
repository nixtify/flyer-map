//! Who may store a piece of map, and how many a day. The free plan lets the whole account write 1000 keys a day (ARCHITEKTUR.md §5a): nobody
//! may use that up for all the others.
use crate::{
    auth::Caller,
    directory::quota,
    env::Env,
    error::{fail, Code, Done},
};
use fm_host::db::Db;
use fm_identity::Role;

/// A piece is never larger than this (a dense cell is a few hundred kB).
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const PER_PERSON: u32 = 200;
pub const PER_ORGANISATION: u32 = 400;

/// The Organisation somebody may draw a Gebiet in, and with it store its map.
pub fn may_store(caller: Option<&Caller>, now: u64) -> Done<String> {
    let caller = caller.ok_or_else(|| fail(Code::Unauthorized, "sign in first"))?;
    let draws = caller.access.active(now).find(|g| matches!(g.role, Role::Owner | Role::Admin | Role::Lead)).map(|g| g.scope.org().0.clone());
    draws.ok_or_else(|| fail(Code::Forbidden, "only who may draw a Gebiet uploads its map"))
}

/// One new piece is about to be written.
pub async fn take_one<D: Db>(db: &D, env: &Env, person: &str, org: &str) -> Done<()> {
    let now = env.now();
    let ok = quota::take(db, &format!("pieces|{person}"), PER_PERSON, now).await? && quota::take(db, &format!("pieces|{org}"), PER_ORGANISATION, now).await?;
    if ok {
        Ok(())
    } else {
        Err(fail(Code::RateLimited, "enough maps for today"))
    }
}
