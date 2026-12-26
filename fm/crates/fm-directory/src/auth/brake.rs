//! The brake against guessing, in front of every secret that can be tried: sign-in names, invitation codes, recovery codes. Keys are hashed
//! so the table does not hold addresses or names.
//!
//! Only failures count, and a stranger must not be able to shut somebody out by failing on purpose in their name. So a device that has
//! signed in as this person before (`device`) is counted apart from strangers: alone, and with the other such devices of the person (whoever
//! once knew the password may hold many marks). And strangers are counted three ways: this name from this place, this name
//! from anywhere, and the place whatever the name.
use super::device;
use crate::{
    directory::{persons::Person, throttle},
    env::Env,
    error::{fail, Code, Done},
};
use fm_host::{db::Db, http::request::Request};
use fm_identity::token::hash_token;
use std::{future::Future, net::IpAddr};

/// Failures within ten minutes that lock a key for ten minutes.
const NAME_AT_PLACE: u32 = 8;
const NAME_ANYWHERE: u32 = 60;
const DEVICE: u32 = 8;
/// A whole group may sit behind one address (the wifi of the Verein, a phone network).
pub const PLACE: u32 = 40;
/// For the setup key: nobody but the owner has a reason to try.
pub const SETUP: u32 = 8;
/// Asking for a passkey challenge writes a row each time.
pub const ASKING: u32 = 60;

pub struct Key {
    id: String,
    most: u32,
    /// Forgotten when the right secret comes. A place is not: whoever has an account could else start their guessing over with each sign-in.
    forgiven: bool,
}

fn id(what: &str, subject: &str) -> String {
    format!("{what}:{}", &hash_token(&format!("{what}|{subject}"))[..32])
}

/// Where the request comes from, as far as the platform tells it. An IPv6 customer has 2^64 addresses at least: they count as one.
fn place_of(request: &Request) -> String {
    let address = request.header("cf-connecting-ip").or_else(|| request.header("x-forwarded-for")).unwrap_or("-");
    match address.parse::<IpAddr>().map(|a| a.to_canonical()) {
        Ok(IpAddr::V6(a)) => a.segments()[..4].iter().map(|s| format!("{s:x}:")).collect(),
        Ok(a) => a.to_string(),
        Err(_) => address.to_string(),
    }
}

/// The caller's place, whatever they try there.
pub fn place(request: &Request, what: &str, most: u32) -> Key {
    Key { id: id(what, &place_of(request)), most, forgiven: false }
}

/// One person's own secret (changing a password while signed in).
pub fn own(what: &str, subject: &str) -> Key {
    Key { id: id(what, subject), most: NAME_AT_PLACE, forgiven: true }
}

/// Trying a secret of the name `handle`; `person` is who has it, if anybody.
pub fn name(request: &Request, env: &Env, what: &str, handle: &str, person: Option<&Person>) -> Vec<Key> {
    if let Some((person, known)) = person.and_then(|p| Some((p, device::known(request, env, &p.id)?))) {
        return vec![
            Key { id: id("device", &known), most: DEVICE, forgiven: true },
            Key { id: id("devices", &person.id), most: NAME_ANYWHERE, forgiven: true },
        ];
    }
    let here = format!("{handle}|{}", place_of(request));
    vec![
        place(request, what, PLACE),
        Key { id: id("name-here", &here), most: NAME_AT_PLACE, forgiven: true },
        Key { id: id("name", handle), most: NAME_ANYWHERE, forgiven: true },
    ]
}

/// When it was counted.
async fn take<D: Db>(db: &D, env: &Env, keys: &[Key]) -> Done<u64> {
    let now = env.now();
    let counted = keys.iter().map(|k| (k.id.as_str(), k.most)).collect::<Vec<_>>();
    if !throttle::take(db, &counted, now).await? {
        return Err(fail(Code::RateLimited, "too many attempts"));
    }
    Ok(now)
}

/// Lets `attempt` try a secret, unless one of the keys is locked. It counts as a failure from the start, and only a right secret, or an answer
/// that says nothing about the secret, takes that back: so many attempts at once are no way around the count, nor is hanging up before the answer.
pub async fn guard<D: Db, T>(db: &D, env: &Env, keys: &[Key], attempt: impl Future<Output = Done<T>>) -> Done<T> {
    let taken = take(db, env, keys).await?;
    let done = attempt.await;
    let give_back = |k: &Key| throttle::give_back_stmt(&k.id, k.most, taken);
    match &done {
        // also the moment to throw away what nobody will ask for again: rare enough to read the whole table
        Ok(_) => {
            let taken_back = keys.iter().map(|k| if k.forgiven { throttle::clear_stmt(&k.id) } else { give_back(k) });
            db.batch(&taken_back.chain([throttle::sweep_stmt(env.now())]).collect::<Vec<_>>()).await?;
        }
        Err(f) if matches!(f.code, Code::InvalidCredentials | Code::InviteInvalid | Code::SignupClosed) => {}
        // what went wrong is the answer, even when the count then stays one too high
        Err(_) => drop(db.batch(&keys.iter().map(give_back).collect::<Vec<_>>()).await),
    }
    done
}

/// Counts every request, right or wrong: for what costs something each time.
pub async fn each<D: Db>(db: &D, env: &Env, keys: &[Key]) -> Done<()> {
    take(db, env, keys).await.map(|_| ())
}
