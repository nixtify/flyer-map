//! The places of the app and the ways between them: what opens over the map, what led there, and back again.
use super::state::{Form, Ui};
use fm_domain::{GebietId, Key};
use leptos::prelude::*;

/// A part of the page of a Gruppe, each a page of its own.
#[derive(Clone, Debug, PartialEq)]
pub enum Teil {
    /// The way to the others.
    Start,
    Personen,
    /// One of them, by the id of the person.
    Person(String),
    /// Taking them out of it.
    Entfernen(String),
    /// What its Members may do (W7).
    Rechte,
    Link,
    /// Another code for its link.
    LinkNeu,
    Gebiete,
    /// Its name and colour.
    Bearbeiten,
    Loeschen,
}

/// The sheet that is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Gebiet(GebietId),
    /// The notes of a Gebiet (P8).
    Notes(GebietId),
    /// The page of a Gruppe (P2), or one part of it.
    Gruppe(fm_domain::GruppeId, Teil),
    /// The page of a Lauf (FEATURES.md P6).
    Lauf(fm_domain::LaufId),
    /// Correct it: name, whether it counts; and delete it (W7b).
    LaufEdit(fm_domain::LaufId),
    LaufRemove(fm_domain::LaufId),
    House(GebietId, Key),
    Settings,
    /// The Aktion itself: name, tasks, time window, template (only for who runs it).
    Aktion,
    Help,
    /// How to put the app on the device, for each kind of device.
    Install,
    /// What the app knows about itself (FEATURES.md P1, as v5).
    Diagnose,
    /// Report a problem or an idea, and what goes along (FEATURES.md W10).
    Melden,
    MeldenBereich,
    MeldenLog,
    /// What was reported in this Aktion, only of one Bereich if wanted, one of it by its id, and its log.
    Meldungen,
    MeldungenBereich,
    Meldung(String),
    MeldungLog(String),
    /// Invite people: whom, where to, how long the link holds, and the link (P5).
    Invite,
    /// Its QR code and short code, to be held out to somebody.
    InviteQr,
    /// Join with a code, typed or scanned.
    Join,
    /// Name and Gruppe of a Gebiet just drawn.
    SaveDrawing,
    /// Start a Lauf in a Gebiet, and go marking in it at once (FEATURES.md N5).
    StartLauf(GebietId),
    /// How far everybody is (FEATURES.md W11).
    Fortschritt,
    /// How one Gebiet got there, in one task.
    Verlauf(fm_domain::BlattId),
    /// The same on a phone with the map over it, where every Lauf has its colour.
    VerlaufKarte(fm_domain::BlattId),
    /// What the Läufe took, for the Leitung.
    Auswertung,
}

impl Place {
    /// It is looked at on the map: also on a phone it leaves that in view.
    pub fn on_map(&self) -> bool {
        matches!(self, Place::House(..) | Place::VerlaufKarte(_))
    }
}

impl Ui {
    pub fn show(self, place: Place) {
        // the kind of place only (never which Gebiet or house), as a step of the report
        let kind = format!("{place:?}");
        fm_diag::breadcrumb(&format!("open.{}", kind.split(['(', ' ', '{']).next().unwrap_or("").to_lowercase()), None);
        let now = self.place.get_untracked();
        if let Some(now) = now.clone().filter(|now| now != &place) {
            self.scrolled.update_value(|s| {
                s.retain(|(at, _)| at != &now && at != &place);
                s.push((now, crate::platform::focus::scrolled()));
            });
        }
        self.trail.update(|t| step(t, now, &place));
        self.stand_at(place);
    }

    /// Open a place that is no step on from the open one: chosen in the rail, in a list beside the map, on the map or in the search.
    pub fn enter(self, place: Place) {
        self.place.set(None);
        self.trail.set(Vec::new());
        self.scrolled.set_value(Vec::new());
        self.draft.set_value(None);
        self.show(place);
    }

    /// How far down the open place starts: where the person left it when they come back to it, else at its top.
    pub fn starts_at(self) -> i32 {
        self.place.with_untracked(|p| self.scrolled.with_value(|s| s.iter().find(|(at, _)| Some(at) == p.as_ref()).map_or(0, |(_, y)| *y)))
    }

    fn stand_at(self, place: Place) {
        self.selected.set(marked(&place));
        self.place.set(Some(place));
    }

    /// One step back: to the place that led here, or out of the last one.
    pub fn back(self) {
        match self.trail.try_update(Vec::pop).flatten() {
            Some(place) => {
                fm_diag::breadcrumb("back", None);
                self.stand_at(place);
            }
            None => self.close(),
        }
    }

    /// Back from something that is not there any more, past the places that were about it (`gone`).
    pub fn leave(self, gone: impl Fn(&Place) -> bool) {
        self.trail.update(|t| t.retain(|place| !gone(place)));
        self.back();
    }

    pub fn close(self) {
        fm_diag::breadcrumb("close", None);
        self.trail.set(Vec::new());
        self.scrolled.set_value(Vec::new());
        self.draft.set_value(None);
        self.place.set(None);
        self.selected.set(None);
    }

    pub fn close_list(self) {
        self.filter.set(String::new());
        self.studio.set(false);
    }

    /// To the map: on a phone everything lies over it.
    pub fn to_map(self) {
        self.close();
        if self.form.get_untracked() == Form::Phone {
            self.studio.set(false);
        }
    }
}

/// The house on the map that is marked is always the one whose sheet is open.
fn marked(place: &Place) -> Option<Key> {
    match place {
        Place::House(_, key) => Some(key.clone()),
        _ => None,
    }
}

/// The way back when `next` opens over `now`. A place that is on the way already is gone back to, so two places that lead to each other do not
/// make it longer and longer; one house after the other is a look around on the map, not a way.
fn step(trail: &mut Vec<Place>, now: Option<Place>, next: &Place) {
    if let Some(at) = trail.iter().position(|p| p == next) {
        trail.truncate(at);
    } else if let Some(now) = now.filter(|now| now != next && !matches!((now, next), (Place::House(..), Place::House(..)))) {
        trail.push(now);
    }
}

#[cfg(test)]
mod tests {
    use super::{marked, step, Place};
    use fm_domain::{GebietId, Key, LaufId};

    #[test]
    fn the_way_back_is_the_way_here() {
        let (gebiet, lauf) = (Place::Gebiet(GebietId::new("g")), Place::Lauf(LaufId::new("l")));
        let mut trail = Vec::new();
        step(&mut trail, None, &gebiet);
        assert!(trail.is_empty(), "from the map: back is the map");
        step(&mut trail, Some(gebiet.clone()), &gebiet);
        assert!(trail.is_empty(), "the same place again is no step");
        step(&mut trail, Some(gebiet.clone()), &lauf);
        assert_eq!(trail, vec![gebiet.clone()]);
        step(&mut trail, Some(lauf.clone()), &gebiet);
        assert!(trail.is_empty(), "to where one came from is a step back, not a longer way");
        step(&mut trail, Some(Place::Fortschritt), &gebiet);
        step(&mut trail, Some(gebiet.clone()), &lauf);
        assert_eq!(trail, vec![Place::Fortschritt, gebiet.clone()]);
        step(&mut trail, Some(lauf), &gebiet);
        assert_eq!(trail, vec![Place::Fortschritt], "and only as far as that");
    }

    #[test]
    fn houses_in_a_row_are_no_way() {
        let house = |k: &str| Place::House(GebietId::new("g"), Key::new(k));
        let mut trail = Vec::new();
        step(&mut trail, Some(house("a")), &house("b"));
        assert!(trail.is_empty());
    }

    #[test]
    fn the_marked_house_is_the_open_one() {
        assert_eq!(marked(&Place::House(GebietId::new("g"), Key::new("a"))), Some(Key::new("a")));
        assert_eq!(marked(&Place::Gebiet(GebietId::new("g"))), None);
    }
}
