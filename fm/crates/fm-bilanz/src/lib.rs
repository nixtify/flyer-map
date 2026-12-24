//! How far an Aktion is and what it took (FEATURES.md W11). Everything is counted from the state a device holds; nothing here is stored or sent.
//!
//! - [`Progress`]: how far a Gebiet is, the one rule for it.
//! - [`verlauf`]: how one Gebiet got there, Lauf by Lauf. The shares always add up to the progress shown.
//! - [`feed`]: every Gebiet of a task with its ended Läufe, and all of them together.
//! - [`auswertung`]: what the ended Läufe took, together, per Gruppe and per Gebiet. It knows Läufe and Gruppen, never single people.
//! - [`laeufe_csv`]: the same Läufe as a table for a spreadsheet.
mod auswertung;
mod csv;
mod feed;
mod stand;
mod verlauf;

pub use auswertung::{auswertung, Auswertung, Summe};
pub use csv::{laeufe_csv, Koepfe, SPALTEN};
pub use feed::{feed, Feed, Zeile};
pub use stand::Progress;
pub use verlauf::{verlauf, Anteil, Eintrag, Verlauf};

use fm_domain::{Aufgabe, Gebiet, Lauf, LaufStatus, World};

/// How many houses a Gebiet has, as counted when its map was pinned (0 before): known without putting its ground together, so a list of many
/// Gebiete costs nothing.
pub fn houses(gebiet: &Gebiet) -> u32 {
    gebiet.map.as_ref().map_or(0, |m| m.houses)
}

/// The most people who were out with a Lauf at once. (`Lauf::persons` says how many there were at the end, when some have often gone home.)
pub fn most_persons(lauf: &Lauf) -> u16 {
    lauf.changes().iter().filter(|c| !c.paused).map(|c| c.persons).max().unwrap_or(lauf.persons)
}

/// Until when a Lauf counts: the end of its last stretch that was no pause. (`now` while it is under way and nobody rests.)
pub fn counts_until(lauf: &Lauf, now: u64) -> u64 {
    let end = lauf.ended_at.unwrap_or(now);
    let clock = lauf.clock(end);
    let until = clock.iter().skip(1).map(|c| c.at).chain([end]);
    clock.iter().zip(until).filter(|(from, to)| !from.paused && *to > from.at).map(|(_, to)| to).last().unwrap_or(lauf.started_at)
}

/// The ended Läufe of a task, also those in a Gebiet that has been deleted since: the work was done.
fn ended(world: &World, aufgabe: Aufgabe) -> impl Iterator<Item = &Lauf> {
    let of = move |l: &Lauf| world.gebiete.get(&l.blatt.gebiet).and_then(|held| held.value.aufgabe(&l.blatt));
    world.laeufe.values().filter(move |l| l.status == LaufStatus::Ended && of(l) == Some(aufgabe))
}
