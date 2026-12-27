//! Whether what the person did here is with the server yet, as the search bar says it. Only what the device knows: how many edits the server has
//! not answered. Whether another device has them already is nothing it could know, and is never said.
use crate::text::t;
use fm_client::Device;

/// How long edits may be on their way over a running connection before it is said: two beats of the server (4 s each), so that marking with a
/// good connection shows nothing.
const SLOW_MS: u64 = 8_000;
/// How long it is said that the server has them all.
const ARRIVED_MS: u64 = 2_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Connected: they go out by themselves, or are waiting for their answer.
    Open,
    /// No connection right now.
    Down,
    /// The server takes nothing from this app any more: it is too old, or the person has no access.
    Shut,
}

/// What is not confirmed, right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rest {
    pub count: usize,
    pub way: Way,
}

impl Rest {
    /// `network`: whether the browser has one. It knows at once that it has none, while a channel that nothing comes through any more can still count
    /// as open for minutes.
    pub fn of(device: &Device, network: bool) -> Rest {
        let way = match (device.is_shut(), device.is_live() && network) {
            (true, _) => Way::Shut,
            (false, true) => Way::Open,
            (false, false) => Way::Down,
        };
        Rest { count: device.waiting(), way }
    }

    /// There is a connection, as the settings and the map say it too.
    pub fn is_open(self) -> bool {
        self.way == Way::Open
    }

    /// All of it in words, beside the word whether there is a connection.
    pub fn words(self) -> String {
        match (self.count, self.way) {
            (0, Way::Open) => t().verbindung_alles_da(),
            (0, _) => t().verbindung_getrennt(),
            (n, Way::Open) => t().verbindung_unbestaetigt(n),
            (n, Way::Down) => t().verbindung_wartet(n),
            (n, Way::Shut) => t().verbindung_abgewiesen(n),
        }
    }
}

/// What the search bar shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sign {
    #[default]
    Nothing,
    Waiting(Rest),
    /// What was shown as waiting has been taken by the server.
    Arrived,
}

/// Follows what waits over time, so that the sign comes only when there is something to know.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ausgang {
    sign: Sign,
    /// How many waited when last looked.
    count: usize,
    /// When the server last took something, or there was nothing to take.
    moved: u64,
    /// How many of those the sign came for are still not taken: what is done meanwhile over a good connection does not hold it.
    behind: usize,
    /// When the waiting that is or was shown began to be.
    shown: u64,
    /// When all of it had arrived.
    arrived: u64,
}

impl Ausgang {
    /// `rest`: `None` where nobody is in an Aktion. `refused`: when the server last said no to something.
    pub fn look(&mut self, rest: Option<Rest>, refused: Option<u64>, now: u64) -> Sign {
        let Some(rest) = rest else {
            *self = Ausgang::default();
            return self.sign;
        };
        // (the clock of the device was put back)
        for at in [&mut self.moved, &mut self.shown, &mut self.arrived] {
            *at = now.min(*at);
        }
        let taken = self.count.saturating_sub(rest.count);
        if taken > 0 || self.count == 0 {
            self.moved = now;
        }
        self.count = rest.count;
        self.behind = if rest.way == Way::Open { self.behind.saturating_sub(taken) } else { rest.count };
        let slow = now - self.moved >= SLOW_MS;
        let waits = rest.count > 0 && (rest.way != Way::Open || slow || (matches!(self.sign, Sign::Waiting(_)) && self.behind > 0));
        // what was refused has not arrived, and a message says so
        let refused = refused.is_some_and(|at| at >= self.shown);
        self.sign = match self.sign {
            Sign::Waiting(_) if waits => Sign::Waiting(rest),
            _ if waits => {
                (self.shown, self.behind) = (now, rest.count);
                Sign::Waiting(rest)
            }
            _ if rest.count > 0 || refused => Sign::Nothing,
            Sign::Waiting(_) => {
                self.arrived = now;
                Sign::Arrived
            }
            Sign::Arrived if now - self.arrived < ARRIVED_MS => Sign::Arrived,
            _ => Sign::Nothing,
        };
        self.sign
    }
}

#[cfg(test)]
mod tests {
    use super::{Ausgang, Rest, Sign, Way, ARRIVED_MS, SLOW_MS};
    use crate::model::probe::{device, NOW};
    use fm_domain::Body;
    use fm_local::Persona;

    fn rest(count: usize, way: Way) -> Option<Rest> {
        Some(Rest { count, way })
    }

    #[test]
    fn a_good_connection_shows_nothing_however_long_one_marks() {
        let mut a = Ausgang::default();
        // a mark every second, and every fourth second the server takes what has gathered
        for second in 0..60u64 {
            let count = (second % 4) as usize + 1;
            assert_eq!(a.look(rest(count, Way::Open), None, NOW + second * 1_000), Sign::Nothing, "second {second}");
        }
    }

    #[test]
    fn without_a_connection_the_number_is_there_at_once_and_grows() {
        let mut a = Ausgang::default();
        assert_eq!(a.look(rest(0, Way::Down), None, NOW), Sign::Nothing, "nothing done, nothing to say");
        for n in 1..4 {
            assert_eq!(a.look(rest(n, Way::Down), None, NOW), Sign::Waiting(Rest { count: n, way: Way::Down }));
        }
    }

    #[test]
    fn a_connection_that_answers_nothing_is_told_after_a_while() {
        let mut a = Ausgang::default();
        a.look(rest(0, Way::Open), None, NOW);
        a.look(rest(2, Way::Open), None, NOW + 20_000);
        assert_eq!(a.look(rest(3, Way::Open), None, NOW + 20_000 + SLOW_MS - 1), Sign::Nothing);
        assert_eq!(a.look(rest(3, Way::Open), None, NOW + 20_000 + SLOW_MS), Sign::Waiting(Rest { count: 3, way: Way::Open }));
    }

    #[test]
    fn once_shown_it_stays_until_all_is_taken_and_then_says_so_briefly() {
        let mut a = Ausgang::default();
        a.look(rest(5, Way::Down), None, NOW);
        assert_eq!(a.look(rest(5, Way::Open), None, NOW + 100), Sign::Waiting(Rest { count: 5, way: Way::Open }), "connected is not arrived");
        assert_eq!(a.look(rest(1, Way::Open), None, NOW + 200), Sign::Waiting(Rest { count: 1, way: Way::Open }));
        assert_eq!(a.look(rest(0, Way::Open), None, NOW + 300), Sign::Arrived);
        assert_eq!(a.look(rest(0, Way::Open), None, NOW + 299 + ARRIVED_MS), Sign::Arrived);
        assert_eq!(a.look(rest(0, Way::Open), None, NOW + 300 + ARRIVED_MS), Sign::Nothing);
    }

    #[test]
    fn what_was_refused_has_not_arrived() {
        let mut a = Ausgang::default();
        a.look(rest(1, Way::Down), None, NOW);
        assert_eq!(a.look(rest(0, Way::Open), Some(NOW + 50), NOW + 60), Sign::Nothing);
        let mut a = Ausgang::default();
        a.look(rest(1, Way::Down), Some(NOW - 1), NOW);
        assert_eq!(a.look(rest(0, Way::Open), Some(NOW - 1), NOW + 60), Sign::Arrived, "an older no was about something else");
    }

    #[test]
    fn a_no_that_is_heard_a_moment_later_ends_the_word_too() {
        let mut a = Ausgang::default();
        a.look(rest(1, Way::Down), None, NOW);
        assert_eq!(a.look(rest(0, Way::Open), None, NOW + 60), Sign::Arrived);
        assert_eq!(a.look(rest(0, Way::Open), Some(NOW + 70), NOW + 80), Sign::Nothing);
    }

    #[test]
    fn not_all_has_arrived_once_something_new_is_done() {
        let mut a = Ausgang::default();
        a.look(rest(1, Way::Down), None, NOW);
        assert_eq!(a.look(rest(0, Way::Open), None, NOW + 60), Sign::Arrived);
        assert_eq!(a.look(rest(1, Way::Open), None, NOW + 70), Sign::Nothing);
        assert_eq!(a.look(rest(1, Way::Open), None, NOW + 70 + SLOW_MS), Sign::Waiting(Rest { count: 1, way: Way::Open }));
    }

    #[test]
    fn after_a_gap_it_goes_with_what_waited_then_however_much_is_done_since() {
        let mut a = Ausgang::default();
        a.look(rest(5, Way::Down), None, NOW);
        assert!(matches!(a.look(rest(7, Way::Open), None, NOW + 100), Sign::Waiting(_)), "two more, none taken");
        assert_eq!(a.look(rest(2, Way::Open), None, NOW + 200), Sign::Nothing, "the five are there, the two are on their way as ever");
    }

    #[test]
    fn a_clock_put_back_holds_nothing_up() {
        let mut a = Ausgang::default();
        a.look(rest(1, Way::Down), None, NOW);
        a.look(rest(0, Way::Open), None, NOW + 60);
        a.look(rest(0, Way::Open), None, NOW - 3_600_000);
        assert_eq!(a.look(rest(0, Way::Open), None, NOW - 3_600_000 + ARRIVED_MS), Sign::Nothing);
    }

    #[test]
    fn another_aktion_starts_with_nothing() {
        let mut a = Ausgang::default();
        a.look(rest(4, Way::Down), None, NOW);
        assert_eq!(a.look(None, None, NOW + 1), Sign::Nothing);
        assert_eq!(a.look(rest(0, Way::Open), None, NOW + 2), Sign::Nothing, "the 4 of the other one did not arrive");
    }

    #[test]
    fn the_device_is_asked_what_it_knows() {
        let mut lead = device(Persona::Lead);
        assert_eq!(Rest::of(&lead, true), Rest { count: 0, way: Way::Down }, "never connected");
        let id = lead.world().gebiete.keys().next().cloned().expect("the try-out has some");
        lead.act(Body::GebietRemove { id, base_rev: 0 }, NOW);
        assert_eq!(Rest::of(&lead, true).count, 1);
    }

    #[test]
    fn every_case_has_words_with_its_number() {
        for way in [Way::Open, Way::Down, Way::Shut] {
            assert!(Rest { count: 12, way }.words().contains("12"));
            assert!(!Rest { count: 0, way }.words().contains('0'));
        }
    }
}
