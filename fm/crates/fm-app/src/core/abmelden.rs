//! Signing out of a device that others may use. Two things have to end: what the person kept here, and their session, whose cookie only the server
//! can take away. Either can fail. So that it is begun is written down first, and as long as the server has not confirmed the end of the session,
//! nobody is asked for with that cookie: the app goes on signing out at every start and whenever there may be a network again.
//!
//! Its answer takes the cookie away, whoever it belongs to by then. So it is asked by one tab at a time, and an answer that takes too long is given
//! up: none may arrive after somebody else has signed in.
use super::{directory, locks, net, store};
use serde_json::json;
use std::cell::RefCell;

/// Whose session is still to be ended (their id), for every tab. Not among what [`store::forget`] takes away.
const SESSION: &str = "fm7/abmelden";
/// Whose things the browser would not delete, though their session is over: one key for each person.
const TRACES: &str = "fm7/abmelden-rest/";
/// So long the server has for its answer.
const WAIT_MS: u32 = 10_000;

thread_local! {
    /// Whose session is to be ended, where the device had no room to write it down.
    static UNWRITTEN: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// How far it came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// Nobody is signing out (any more).
    Nothing,
    /// The server has not confirmed it: the cookie still opens the door.
    Session,
}

fn pending() -> Option<String> {
    store::read_small(SESSION).or_else(|| UNWRITTEN.with_borrow(Clone::clone))
}

/// `person` signs out. From here on nobody comes in with their session; [`go_on`] does the rest.
pub fn begin(person: &str) {
    if !store::put_small(SESSION, person) {
        UNWRITTEN.set(Some(person.to_string()));
    }
}

/// Did a change another tab made to what is kept under `key` (`None`: to everything) begin or end a signing out?
pub fn concerns(key: Option<&str>) -> bool {
    key.is_none_or(|key| key == SESSION)
}

/// Go on with a signing out, if there is one.
pub async fn go_on() -> Left {
    if pending().is_none() {
        return Left::Nothing;
    }
    // (`None`: it is being done already)
    locks::if_free(SESSION, finish()).await;
    // what counts is what is written down now: it may have ended elsewhere meanwhile
    if pending().is_some() {
        Left::Session
    } else {
        Left::Nothing
    }
}

async fn finish() {
    // (it may have ended before this one's turn, and then the cookie is somebody else's)
    let Some(person) = pending() else { return };
    directory::forget();
    let gone = store::forget(&person).await;
    // what was deleted made room
    if UNWRITTEN.with_borrow(Option::is_some) && store::put_small(SESSION, &person) {
        UNWRITTEN.set(None);
    }
    // (it answers so without a session, too)
    if !matches!(net::json_within("POST", "/v6/session/logout", json!({}), WAIT_MS).await, Ok((200, _))) {
        fm_diag::count("abmelden.offen", 1);
        return;
    }
    if gone.is_err() {
        store::put_small(&format!("{TRACES}{person}"), "1");
    }
    UNWRITTEN.set(None);
    store::drop_small(SESSION);
}

/// Nobody is signed in: try again to delete what stayed of those before. `true`: something is still there.
pub async fn traces_stay() -> bool {
    let mut stay = false;
    for (key, _) in store::with_prefix(TRACES) {
        if store::forget(&key[TRACES.len()..]).await.is_ok() {
            store::drop_small(&key);
        } else {
            stay = true;
        }
    }
    stay
}

/// `person` is signed in here again: what is on the device is theirs to keep.
pub fn welcome(person: &str) {
    store::drop_small(&format!("{TRACES}{person}"));
}
