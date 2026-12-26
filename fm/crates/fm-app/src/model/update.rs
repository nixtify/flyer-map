//! When the app moves to a version that has arrived on the device. Pure, tested without a browser: `app/update.rs` gathers the facts and does
//! what is said here.

/// How long nobody must have touched the app before it changes under their eyes (ms).
pub const QUIET_MS: f64 = 10_000.0;

/// What is going on at the moment the new version waits.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Something would be lost: words being typed, a Meldung not sent, or edits the device could not store. Nothing changes the version then, not even a tap.
    pub unsaved: bool,
    /// The person asked for it.
    pub wanted: bool,
    /// The person looked for it by hand: they want to know at once, and are asked once more, because it starts the app anew.
    pub asked: bool,
    /// Marking, drawing, out in a Lauf, writing a Meldung, a map being made, or the try-out (it would start over): only the person can say when.
    pub at_work: bool,
    /// Something is open that a new start would close: a sheet, a list, the search, the own position.
    pub reading: bool,
    /// The app is not on the screen.
    pub hidden: bool,
    /// Since the last touch or key (ms).
    pub untouched_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Change now, by itself.
    Switch,
    /// Say that it is there; the person changes when it suits.
    Offer,
    /// Nothing yet: a better moment comes soon.
    Wait,
}

pub fn next(m: Moment) -> Next {
    if m.unsaved {
        Next::Wait
    } else if m.wanted {
        Next::Switch
    } else if m.at_work {
        Next::Offer
    } else if m.hidden || (!m.reading && m.untouched_ms >= QUIET_MS) {
        Next::Switch
    } else if m.asked {
        Next::Offer
    } else {
        Next::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDLE: Moment = Moment { unsaved: false, wanted: false, asked: false, at_work: false, reading: false, hidden: false, untouched_ms: f64::INFINITY };

    #[test]
    fn work_is_never_interrupted_not_even_out_of_sight() {
        assert_eq!(next(Moment { at_work: true, ..IDLE }), Next::Offer);
        assert_eq!(next(Moment { at_work: true, hidden: true, ..IDLE }), Next::Offer);
    }

    #[test]
    fn a_tap_changes_it_in_the_middle_of_work_but_never_at_the_price_of_an_edit() {
        assert_eq!(next(Moment { wanted: true, at_work: true, reading: true, untouched_ms: 0.0, ..IDLE }), Next::Switch);
        assert_eq!(next(Moment { wanted: true, unsaved: true, ..IDLE }), Next::Wait);
        assert_eq!(next(Moment { unsaved: true, at_work: true, hidden: true, ..IDLE }), Next::Wait);
    }

    #[test]
    fn it_changes_by_itself_only_when_nobody_notices() {
        assert_eq!(next(IDLE), Next::Switch);
        assert_eq!(next(Moment { untouched_ms: 2_000.0, ..IDLE }), Next::Wait);
        assert_eq!(next(Moment { reading: true, ..IDLE }), Next::Wait);
        assert_eq!(next(Moment { reading: true, hidden: true, untouched_ms: 0.0, ..IDLE }), Next::Switch);
    }

    #[test]
    fn who_looked_for_it_is_told_at_once_even_with_the_settings_open() {
        assert_eq!(next(Moment { asked: true, reading: true, untouched_ms: 0.0, ..IDLE }), Next::Offer);
        assert_eq!(next(Moment { asked: true, untouched_ms: 2_000.0, ..IDLE }), Next::Offer);
        assert_eq!(next(Moment { asked: true, unsaved: true, reading: true, ..IDLE }), Next::Wait, "never at the price of an edit");
        assert_eq!(next(Moment { asked: true, ..IDLE }), Next::Switch, "and nobody has to answer once they have gone");
    }
}
