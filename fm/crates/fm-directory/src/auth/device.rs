//! A device that has signed in as a person before. It keeps a mark in a cookie of its own that outlives the session; the brake counts it alone
//! (`brake`), so that strangers failing in this person's name cannot shut it out. The mark lets nobody in: it only gives attempts.
use crate::{env::Env, seal};
use fm_host::http::request::Request;
use fm_identity::b64;

const COOKIE: &str = "__Host-fm-device";
const YEAR_S: u64 = 365 * 86_400;

/// `Set-Cookie` for a device that just signed in. `None` without a server key.
pub fn mark(env: &Env, person_id: &str) -> Option<String> {
    let key = env.config.seal_key.as_deref().and_then(seal::key_from)?;
    let random = (env.random)();
    let (nonce, tag) = (random[..12].try_into().ok()?, b64::encode(&random[12..28]));
    let sealed = seal::seal(&key, &nonce, format!("device|{tag}|{person_id}").as_bytes());
    Some(format!("{COOKIE}={sealed}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={YEAR_S}"))
}

/// The tag of this device if it carries a mark of this person.
pub fn known(request: &Request, env: &Env, person_id: &str) -> Option<String> {
    let key = env.config.seal_key.as_deref().and_then(seal::key_from)?;
    let plain = String::from_utf8(seal::open(&key, request.cookie(COOKIE)?)?).ok()?;
    let mut parts = plain.splitn(3, '|');
    let (kind, tag, person) = (parts.next()?, parts.next()?, parts.next()?);
    (kind == "device" && person == person_id).then(|| tag.to_string())
}
