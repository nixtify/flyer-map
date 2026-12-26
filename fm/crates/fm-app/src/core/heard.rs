//! What the person is told about what happened, in words.
use crate::ui::Snack;
use fm_domain::Reason;

/// What happened that the person should hear about, in words.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The server said no to something the person did.
    No(Reason),
    /// The server has used up its day: edits wait on the device.
    Later,
    /// Access to the Aktion is gone.
    Shut,
    /// The app is older than the server.
    Update,
    /// Something went wrong in the app, in its words.
    Said(String),
    /// Something to know that is no fault of the app.
    Told(String),
    /// Something done that went well: said quietly (FEATURES.md U9), not as a message.
    Done(String),
}

/// The words for what was heard.
pub fn snack_of(heard: &Heard) -> Snack {
    match heard {
        Heard::No(reason) => Snack::say(format!("Nicht gespeichert: {}", crate::model::words::reason(reason))),
        // (nothing to report: the server takes nothing more today, or nothing from this person, or this version is known to be too old)
        Heard::Later => Snack::tell("Der Server ist für heute voll. Deine Änderungen warten auf dem Gerät."),
        Heard::Shut => Snack::tell("Du hast keinen Zugang mehr zu dieser Aktion."),
        Heard::Update => Snack::tell(crate::model::words::UPDATE_NEEDED),
        Heard::Said(text) => Snack::say(text),
        Heard::Told(text) | Heard::Done(text) => Snack::tell(text),
    }
}
