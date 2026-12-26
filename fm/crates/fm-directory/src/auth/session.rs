//! Opening a session for a person, whichever way they proved who they are.
use super::caller::cookie;
use crate::{
    directory::{
        meldungen,
        sessions::{self, Session},
    },
    env::Env,
};
use fm_host::db::{Db, Stmt};
use fm_identity::token;

/// A new session, the statement that writes it (it goes with whatever else is written then), and the `Set-Cookie` value that carries its token.
pub struct Opening {
    pub session: Session,
    pub insert: Stmt,
    pub set_cookie: String,
}

pub fn new(env: &Env, person_id: &str, via: &str, label: &str) -> Opening {
    let now = env.now();
    let ttl_ms = env.config.session_days * 86_400_000;
    let secret = token::new_token(&(env.random)());
    let session = Session {
        id: env.id("s"),
        person_id: person_id.to_string(),
        label: crate::directory::persons::clean_name(label, "Gerät"),
        via: via.to_string(),
        created_at: now,
        last_seen_at: now,
        expires_at: now + ttl_ms,
        revoked_at: None,
    };
    Opening { insert: sessions::insert_stmt(&session, &token::hash_token(&secret)), session, set_cookie: cookie(&secret, ttl_ms / 1000) }
}

/// Nothing runs here by the clock: somebody signing in is the moment that comes even when nobody looks at the Meldungen any more.
pub async fn opened<D: Db>(db: &D, env: &Env) {
    if let Err(e) = meldungen::sweep(db, env.now()).await {
        // the person is signed in all the same, and the next one tries again
        (env.log)(&serde_json::json!({ "lvl": "error", "msg": "meldungen not swept", "cause": e.message }).to_string());
    }
}
