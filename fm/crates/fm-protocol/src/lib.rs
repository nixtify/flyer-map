//! The protocol between a device and the server of an Aktion (ARCHITEKTUR.md §4.3). One ordered channel carries commands one way and answers, entries
//! and what is passing (who is there, how far a Gebiet is) the other; the same messages go over HTTP where a network lets no WebSocket through.
//!
//! Every frame says which version it speaks. New fields are added with a default, so a device and a server one step apart still understand
//! each other; a change that cannot be made that way raises [`VERSION`].
mod directory;
mod frame;
pub mod meldung;
mod view;

pub use directory::{code_in, display_code, normalize_code, Invite, Offer, People, PeopleAsk, Person, CODE_LEN, CODE_LETTERS};
pub use frame::{ClientFrame, ClientMsg, Online, ProtocolError, Push, Pushed, ServerFrame, ServerMsg, You};
pub use view::{Catchup, SheetPage, Snapshot};

/// The protocol version in every frame.
pub const VERSION: u16 = 13;
/// Counts up when the rules change who sees what. The server says it with everything it cuts to a person: a copy made by older rules lacks things
/// (or holds too many), and no entry of the log says so. 1: Helpers see every Gebiet they can collect in. 2: ended Läufe are
/// everybody's to see, private ones only of those who were let in. 3: also those that ended more than two days ago, and how far
/// every Gebiet is that a person knows. 4: also whether somebody said that it is done. 5: notes are read by those who work where they are,
/// and collecting in one Gebiet shows the outline of no other. 6: who was in an ended Lauf is told to those who read its sheet.
/// 7: a private Lauf that is gone on with is gone from the sight of those who saw it when it had ended.
pub const SIGHT: u32 = 7;
/// Commands in one HTTP push.
pub const MAX_COMMANDS: usize = 100;
/// Entries in one catch-up answer.
pub const MAX_PAGE_ENTRIES: u32 = 1_000;
