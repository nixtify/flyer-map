//! The clock of the Lauf the person is in, as the map and the tiles show it.
use super::overview::running;
use fm_client::Device;
use fm_domain::Lauf;

/// The Lauf the person is in: the one they are out with, else the newest under way that they opened (it runs on while they look at the map).
pub fn own(device: &Device) -> Option<&Lauf> {
    let world = device.world();
    let out_with = device.lauf().and_then(|l| world.laeufe.get(l));
    out_with.or_else(|| running(world).into_iter().find(|l| l.by == device.me().principal))
}

/// The whole seconds on the clock of the own Lauf. A tick of its own: counted by the seconds of the day, the clock would stand for two and
/// then jump, wherever both turn over at nearly the same time.
pub fn seconds(device: &Device, now: u64) -> Option<u64> {
    own(device).map(|l| l.time(device.server_time(now)).ran / 1_000)
}

/// How long a Lauf has run at `now` (the time of the device), pauses left out: "12:34", from an hour on "1:02:34".
pub fn reading(device: &Device, lauf: &Lauf, now: u64) -> String {
    clock(lauf.time(device.server_time(now)).ran)
}

fn clock(ms: u64) -> String {
    let s = ms / 1_000;
    match (s / 3_600, s / 60 % 60, s % 60) {
        (0, m, s) => format!("{m}:{s:02}"),
        (h, m, s) => format!("{h}:{m:02}:{s:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{clock, own, reading, seconds};
    use crate::model::probe::{device, NOW};
    use fm_domain::{BlattId, Body, GebietId, Join, LaufId, LaufIn};
    use fm_local::Persona;

    #[test]
    fn minutes_and_seconds_then_hours() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(754_999), "12:34");
        assert_eq!(clock(3_600_000 + 2 * 60_000 + 4_000), "1:02:04");
    }

    #[test]
    fn only_a_lauf_one_is_in_has_a_clock() {
        // the try-out has one Lauf under way, opened by the Lead of Nord
        let mut anna = device(Persona::Member);
        assert!(own(&anna).is_none(), "somebody else's");
        anna.join(Some(LaufId::new("lauf-nordstadt")));
        assert_eq!(own(&anna).map(|l| l.id.as_str()), Some("lauf-nordstadt"), "joined");
        anna.join(None);
        assert!(own(&anna).is_none(), "done with it");
        assert!(own(&device(Persona::Lead)).is_some(), "who opened it is in it, also while looking at the map");
    }

    #[test]
    fn the_seconds_turn_with_the_clock_of_the_lauf() {
        let mut lead = device(Persona::Lead);
        let id = LaufId::new("neu");
        let run = LaufIn { id: id.clone(), blatt: BlattId::own(&GebietId::new("am-hang")), persons: 1, join: Join::Team, at: None };
        lead.act(Body::RunStart { run }, NOW);
        lead.join(Some(id));
        let at = |ms| (seconds(&lead, NOW + ms), reading(&lead, own(&lead).unwrap(), NOW + ms));
        let start = own(&lead).unwrap().started_at - lead.server_time(NOW);
        assert_eq!(at(start + 1_999), (Some(1), "0:01".into()));
        assert_eq!(at(start + 2_000), (Some(2), "0:02".into()));
        assert_eq!(seconds(&device(Persona::Member), NOW), None, "no own Lauf, nothing ticks");
    }

    #[test]
    fn of_several_the_one_out_with_counts() {
        let mut lead = device(Persona::Lead);
        let run = LaufIn { id: LaufId::new("neu"), blatt: BlattId::own(&GebietId::new("am-hang")), persons: 1, join: Join::Team, at: None };
        lead.act(Body::RunStart { run }, NOW);
        assert_eq!(own(&lead).map(|l| l.id.as_str()), Some("neu"), "the newest of the own ones");
        lead.join(Some(LaufId::new("lauf-nordstadt")));
        assert_eq!(own(&lead).map(|l| l.id.as_str()), Some("lauf-nordstadt"));
    }

    #[test]
    fn the_clock_stands_still_in_a_pause() {
        let mut lead = device(Persona::Lead);
        let (id, start) = own(&lead).map(|l| (l.id.clone(), l.started_at)).expect("the Lauf of the try-out");
        lead.act(Body::RunUpdate { id, persons: None, join: None, paused: Some(true), at: Some(start + 90_000) }, NOW);
        let lauf = own(&lead).expect("a pause does not end it");
        assert_eq!(reading(&lead, lauf, start + 60_000), "1:00");
        assert_eq!(reading(&lead, lauf, start + 600_000), "1:30");
    }
}
