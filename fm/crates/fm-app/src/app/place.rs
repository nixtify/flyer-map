//! The places of the app, and the way back from one to the one that led there.
use fm_domain::{GebietId, Key};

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

/// The house on the map that is marked is always the one whose sheet is open.
pub(super) fn marked(place: &Place) -> Option<Key> {
    match place {
        Place::House(_, key) => Some(key.clone()),
        _ => None,
    }
}

/// The way back when `next` opens over `now`. A place that is on the way already is gone back to, so two places that lead to each other do not
/// make it longer and longer; one house after the other is a look around on the map, not a way.
pub(super) fn step(trail: &mut Vec<Place>, now: Option<Place>, next: &Place) {
    if let Some(at) = trail.iter().position(|p| p == next) {
        trail.truncate(at);
    } else if let Some(now) = now.filter(|now| now != next && !matches!((now, next), (Place::House(..), Place::House(..)))) {
        trail.push(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_domain::LaufId;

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
