//! Signing out of a device that others may use. Two things have to end: what the person kept here, and their session, whose cookie only the server
//! can take away. Either can fail. So that it is begun is written down first, and as long as the server has not confirmed the end of the session,
//! nobody is asked for with that cookie: the app goes on signing out at every start and whenever there may be a network again.
use super::{directory, net, store};
use serde_json::json;

/// Whose session is still to be ended (their id). Not among what [`store::forget`] takes away.
const SESSION: &str = "fm7/abmelden";
/// Whose things the browser would not delete, though their session is over.
const TRACES: &str = "fm7/abmelden-rest";

/// How far it came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Nothing,
    /// The session is over, but not everything went from the device.
    Traces,
    /// The server has not confirmed it: the cookie still opens the door.
    Session,
}

pub async fn sign_out(person: &str) -> Left {
    let noted = store::put_small(SESSION, person);
    directory::forget();
    let gone = store::forget(person).await;
    // (what was deleted made room)
    if !noted {
        store::put_small(SESSION, person);
    }
    end_session(person, gone).await
}

/// Go on with a signing out whose session has not ended. `None`: there is none.
pub async fn go_on() -> Option<Left> {
    let person = store::read_small(SESSION)?;
    directory::forget();
    let gone = store::forget(&person).await;
    // another tab may have ended it meanwhile, and then the cookie is somebody else's
    store::read_small(SESSION)?;
    Some(end_session(&person, gone).await)
}

/// Nobody is signed in: try again to delete what stayed of the one before. `true`: it is still there.
pub async fn traces_stay() -> bool {
    let Some(person) = store::read_small(TRACES) else { return false };
    let stay = store::forget(&person).await.is_err();
    if !stay {
        store::drop_small(TRACES);
    }
    stay
}

/// `person` is signed in here again: what is on the device is theirs to keep.
pub fn welcome(person: &str) {
    if store::read_small(TRACES).is_some_and(|before| before == person) {
        store::drop_small(TRACES);
    }
}

async fn end_session(person: &str, gone: Result<(), ()>) -> Left {
    // (it answers so without a session, too)
    if !matches!(net::json("POST", "/v6/session/logout", Some(json!({}))).await, Ok((200, _))) {
        fm_diag::count("abmelden.offen", 1);
        return Left::Session;
    }
    store::drop_small(SESSION);
    if gone.is_ok() {
        return Left::Nothing;
    }
    store::put_small(TRACES, person);
    Left::Traces
}
