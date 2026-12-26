//! The places of the app and the ways between them: what opens over the map, what led there, and back again.
use super::state::{Form, Ui};
use fm_domain::{GebietId, Key};
use leptos::prelude::*;

/// The sheet that is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Gebiet(GebietId),
    /// The notes of a Gebiet (P8).
    Notes(GebietId),
    /// The window of a Gruppe (P2).
    Gruppe(fm_domain::GruppeId),
    /// The page of a Lauf (FEATURES.md P6).
    Lauf(fm_domain::LaufId),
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
    /// What the Läufe took, for the Leitung.
    Auswertung,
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

    pub fn close(self) {
        fm_diag::breadcrumb("close", None);
        self.trail.set(Vec::new());
        self.scrolled.set_value(Vec::new());
        self.place.set(None);
        self.selected.set(None);
    }

    /// A sheet leaves the map in view beside or above it: on a phone only the one of a house, everything else is a page over it.
    pub fn sheet_open(self) -> bool {
        self.place.with_untracked(|p| matches!((p, self.form.get_untracked()), (Some(Place::House(..)), _) | (Some(_), Form::Desktop)))
    }

    /// The feed stands wide beside the map of a desktop, with the timeline of one Gebiet next to it.
    pub fn spread(self) -> bool {
        self.form.get() == Form::Desktop && self.place.with(|p| p == &Some(Place::Fortschritt))
    }

    /// The list is there to see. On a desktop it steps aside for the feed, and for what was opened from it.
    pub fn list_shown(self) -> bool {
        let feed = || self.place.with(|p| p == &Some(Place::Fortschritt)) || self.trail.with(|t| t.contains(&Place::Fortschritt));
        self.studio.get() && !(self.form.get() == Form::Desktop && feed())
    }

    /// The open place lies over the whole screen: nothing under it can be reached.
    pub fn covered(self) -> bool {
        self.form.get() == Form::Phone && self.place.with(|p| p.as_ref().is_some_and(|p| !matches!(p, Place::House(..))))
    }

    /// On a phone a list is a page over the map; not while marking or drawing.
    pub fn listed(self) -> bool {
        self.form.get() == Form::Phone && self.studio.get() && !self.busy()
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
