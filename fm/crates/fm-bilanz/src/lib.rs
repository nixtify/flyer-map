//! How far an Aktion is and what it took (FEATURES.md W11). Everything is counted from the state a device holds; nothing here is stored or sent.
//!
//! - [`stand`]: how far a Gebiet is ([`Progress`]), the one rule for it.
//! - [`Groesse`]: how much ground and how many streets.
//! - [`verlauf`]: how one Gebiet got there, Lauf by Lauf. The shares always add up to the progress shown.
//! - [`Reihe`]: the Läufe of one Gebiet in their order, and which of them settled a house.
//! - [`feed`]: every Gebiet of a task with its ended Läufe, and all of them together.
//! - [`auswertung`]: what the ended Läufe took, together, per Gruppe and per Gebiet. It knows Läufe and Gruppen, never single people.
//! - [`laeufe_csv`]: the same Läufe as a table for a spreadsheet.
mod auswertung;
mod csv;
mod feed;
mod groesse;
mod stand;
mod verlauf;

pub use auswertung::{auswertung, Auswertung, Basis, Summe};
pub use csv::{laeufe_csv, Koepfe, SPALTEN};
pub use feed::{feed, Feed, Zeile};
pub use groesse::Groesse;
pub use stand::{stand, Progress};
pub use verlauf::{verlauf, Anteil, Eintrag, Meldung, Reihe, Verlauf};

use fm_domain::{Aufgabe, Gebiet, Lauf, LaufStatus, World};

/// How many houses a Gebiet has, as counted when its map was pinned (0 before): known without putting its ground together, so a list of many
/// Gebiete costs nothing.
pub fn houses(gebiet: &Gebiet) -> u32 {
    gebiet.map.as_ref().map_or(0, |m| m.houses)
}

/// The most people who were out with a Lauf at once. (`Lauf::persons` says how many there were at the end, when some have often gone home; it is what is
/// left to say when all of its time was guessed.)
pub fn most_persons(lauf: &Lauf, now: u64) -> u16 {
    lauf.stretches(now).into_iter().map(|(_, _, persons)| persons).max().unwrap_or(lauf.persons)
}

/// Until when a Lauf counts: the end of its last stretch that was no pause. (`now` while it is under way and nobody rests.)
pub fn counts_until(lauf: &Lauf, now: u64) -> u64 {
    lauf.stretches(now).last().map_or(lauf.started_at, |(_, to, _)| *to)
}

/// So long without a break nobody is out (ms).
pub const VERGESSEN_AB_MS: u64 = 12 * 60 * 60 * 1000;

/// Did nobody think of ending this Lauf? Where silence says nothing (collecting: [`fm_domain::regung`]) its clock runs on through the night, and what it
/// shows then is no time anybody worked.
pub fn vergessen(lauf: &Lauf) -> bool {
    let Some(end) = lauf.ended_at.filter(|_| lauf.regung.is_none()) else { return false };
    let (mut from, mut to) = (0, 0);
    // (a stretch ends when the number of people changes too: that is no break)
    lauf.stretches(end).into_iter().any(|(began, ended, _)| {
        if began != to {
            from = began;
        }
        to = ended;
        to - from >= VERGESSEN_AB_MS
    })
}

/// The ended Läufe of a task that count (none that was taken back), each with its end; also those in a Gebiet that has been deleted since: the work was done.
fn ended(world: &World, aufgabe: Aufgabe) -> impl Iterator<Item = (&Lauf, u64)> {
    over(world, aufgabe).filter(|(l, _)| l.zurueck.is_none())
}

/// The ended Läufe of a task that were taken back. No number has them; where they were the only ones, that is something else than that none was there.
pub fn zurueckgenommen(world: &World, aufgabe: Aufgabe) -> impl Iterator<Item = &Lauf> {
    over(world, aufgabe).map(|(l, _)| l).filter(|l| l.zurueck.is_some())
}

fn over(world: &World, aufgabe: Aufgabe) -> impl Iterator<Item = (&Lauf, u64)> {
    let end = |l: &'_ Lauf| l.ended_at.filter(|_| l.status == LaufStatus::Ended);
    world.laeufe.values().filter_map(move |l| Some((l, end(l)?))).filter(move |(l, _)| world.aufgabe(&l.blatt) == Some(aufgabe))
}
