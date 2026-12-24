//! The search that is also the command line: Gruppen, Gebiete, Läufe, people, addresses and what the app can do, found by any word or the
//! start of one. What there is to find is put together once ([`Part`]); a keystroke only looks it through ([`find`]).
mod index;
pub mod recent;
mod words;

pub use index::{find, Found, Part, Shared};
pub use words::{fits, fold, natural};

use fm_domain::{GebietId, GruppeId, Key, LaufId};
use serde::{Deserialize, Serialize};

/// What sort of thing was found, in the order in which equally good ones stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Gruppe,
    Gebiet,
    Lauf,
    Person,
    House,
    Command,
}

/// What the app can be told to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    StartLauf,
    People,
    NewGebiet,
    Settings,
    Help,
    Gebiete,
    Laeufe,
    Team,
    Dark,
    Light,
    ShowAll,
    Leave,
}

impl Cmd {
    /// Offered before anything is typed.
    pub const OFTEN: [Cmd; 5] = [Cmd::StartLauf, Cmd::People, Cmd::NewGebiet, Cmd::Settings, Cmd::Help];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    Gruppe(GruppeId),
    Gebiet(GebietId),
    House(GebietId, Key),
    Lauf(LaufId),
    Person(String),
    #[serde(skip)]
    Cmd(Cmd),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    pub title: String,
    /// The line under it. It narrows a search ("Gartenweg 5 Nordstadt") and finds nothing by itself.
    pub sub: String,
    pub target: Target,
    /// More words it is found by (not shown).
    pub also: String,
}

impl Entry {
    pub fn new(kind: Kind, title: impl Into<String>, sub: impl Into<String>, target: Target) -> Entry {
        Entry { kind, title: title.into(), sub: sub.into(), target, also: String::new() }
    }
    pub fn also(mut self, words: impl Into<String>) -> Entry {
        self.also = words.into();
        self
    }
}
