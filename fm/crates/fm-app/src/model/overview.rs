//! The numbers the screens show about a Gebiet and the Läufe, worked out from the device's state.
use crate::text::t;
use fm_domain::{Art, BlattId, Gebiet, GebietId, Lauf, LaufStatus, Status, Tally, World};
use fm_rights::Role;

/// How far a Gebiet is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub houses: u32,
    pub done: u32,
    pub later: u32,
    pub nope: u32,
}

impl Progress {
    pub fn of(tally: &Tally, houses: u32) -> Progress {
        let at = |s: Status| tally.houses[s.index()];
        Progress { houses, done: at(Status::Completed), later: at(Status::Later), nope: at(Status::NotDeliverable) }
    }
    /// Done or not deliverable: nothing more to do there.
    pub fn settled(&self) -> u32 {
        self.done + self.nope
    }
    pub fn percent(&self) -> u32 {
        crate::ui::percent(self.settled(), self.houses)
    }
    pub fn open(&self) -> u32 {
        self.houses.saturating_sub(self.done + self.later + self.nope)
    }
}

/// The line under a Gebiet's name: its Gruppe (or what kind it is) and its size.
/// How many houses a Gebiet has, as counted when its map was pinned (0 before): known without putting its ground together, so a list of
/// many Gebiete costs nothing on the background thread.
pub fn houses(g: &Gebiet) -> u32 {
    g.map.as_ref().map_or(0, |m| m.houses)
}

pub fn gebiet_line(world: &World, g: &Gebiet, houses: u32) -> String {
    let owner = match (g.art, g.gruppe.as_ref().and_then(|id| world.gruppe(id)), g.parent.as_ref().and_then(|p| world.gebiet(p))) {
        (Art::Abholen, _, Some(main)) => t().gebiete_abholen_in(&main.name),
        (Art::Abholen, _, None) => t().gebiete_abholen(),
        (_, Some(gruppe), _) => t().navigation_gruppe_name(&gruppe.name),
        (_, None, _) => t().gebiete_keiner_gruppe(),
    };
    format!("{owner} · {}", t().allgemein_haeuser(houses))
}

/// The Läufe under way, newest first. (A Sonderänderung is none: nobody is out with it.)
pub fn running(world: &World) -> Vec<&Lauf> {
    let mut v: Vec<&Lauf> = world.laeufe.values().filter(|l| l.status == LaufStatus::Active && !l.sonder).collect();
    v.sort_by_key(|l| std::cmp::Reverse(l.started_at));
    v
}

/// The Lauf of a Gebiet that ended last, if it ended within a day of `now` (it can be gone on with, FEATURES.md D1).
pub fn resumable<'w>(world: &'w World, gebiet: &GebietId, now: u64) -> Option<&'w Lauf> {
    world
        .laeufe
        .values()
        .filter(|l| {
            l.blatt == BlattId::own(gebiet)
                && !l.sonder
                && l.status == LaufStatus::Ended
                && l.ended_at.is_some_and(|e| now.saturating_sub(e) <= fm_domain::judge::RESUME_WITHIN_MS)
        })
        .max_by_key(|l| l.ended_at)
}

/// The Lauf under way in a Gebiet; of several, the one that began last.
pub fn running_in<'w>(world: &'w World, gebiet: &GebietId) -> Option<&'w Lauf> {
    running(world).into_iter().find(|l| l.blatt == BlattId::own(gebiet))
}

/// "14:05": the clock time of a moment, in the time zone of the device (`offset_min` east of UTC).
pub fn clock(ms: u64, offset_min: i64) -> String {
    let local = (ms / 60_000) as i64 + offset_min;
    let in_day = local.rem_euclid(24 * 60);
    format!("{:02}:{:02}", in_day / 60, in_day % 60)
}

/// "5.12.": the day of a moment, in the time zone of the device (`offset_min` east of UTC).
pub fn date(ms: u64, offset_min: i64) -> String {
    let days = ((ms / 60_000) as i64 + offset_min).div_euclid(24 * 60);
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{day}.{month}.")
}

/// The strongest role among the grants, for saying who someone is.
pub fn strongest(roles: impl Iterator<Item = Role>) -> Option<Role> {
    roles.min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_counts_what_is_settled() {
        let mut t = Tally::default();
        t.houses[Status::Completed.index()] = 6;
        t.houses[Status::NotDeliverable.index()] = 2;
        t.houses[Status::Later.index()] = 1;
        let p = Progress::of(&t, 10);
        assert_eq!((p.settled(), p.percent(), p.open()), (8, 80, 1));
        assert_eq!(Progress::of(&t, 0).percent(), 0);
    }

    /// What somebody puts right alone is no Lauf one could go with or go on with.
    #[test]
    fn a_sonderaenderung_is_not_under_way() {
        use fm_domain::{Join, LaufId};
        let ended = |at: u64, sonder| Lauf {
            id: LaufId::new(format!("l{at}")),
            blatt: BlattId::own(&GebietId::new("g")),
            gruppe: None,
            persons: 1,
            join: Join::Privat,
            sonder,
            status: LaufStatus::Ended,
            started_at: 0,
            ended_at: Some(at),
            uhr: vec![],
            regung: None,
            geschaetzt: 0,
            houses: 0,
            by: "p".into(),
            rev: 1,
        };
        let world = |laeufe: Vec<Lauf>| World { laeufe: laeufe.into_iter().map(|l| (l.id.clone(), l)).collect(), ..World::default() };
        let g = GebietId::new("g");
        let over = world(vec![ended(10, false), ended(20, true)]);
        assert_eq!(resumable(&over, &g, 30).map(|l| l.ended_at), Some(Some(10)), "the Lauf, not what was put right after it");
        let going = |sonder| Lauf { status: LaufStatus::Active, ended_at: None, ..ended(1, sonder) };
        assert!(running_in(&world(vec![going(true)]), &g).is_none() && running_in(&world(vec![going(false)]), &g).is_some());
    }

    #[test]
    fn the_clock_wraps_around_midnight_and_the_zone() {
        assert_eq!(clock(0, 0), "00:00");
        assert_eq!(clock(13 * 3_600_000 + 5 * 60_000, 60), "14:05");
        assert_eq!(clock(23 * 3_600_000, 120), "01:00");
        assert_eq!(clock(30 * 60_000, -60), "23:30");
    }

    #[test]
    fn the_date_is_the_day_of_the_zone() {
        assert_eq!(date(0, 0), "1.1.");
        // 2026-11-28 23:30 UTC is the 29th in Berlin
        let at = 1_795_908_600_000;
        assert_eq!(date(at, 0), "28.11.");
        assert_eq!(date(at, 60), "29.11.");
        assert_eq!(date(951_782_400_000, 0), "29.2.", "a leap day");
    }

    #[test]
    fn the_strongest_role_is_the_first_in_the_order_of_roles() {
        assert_eq!(strongest([Role::Viewer, Role::Lead, Role::Member].into_iter()), Some(Role::Lead));
        assert_eq!(strongest(std::iter::empty()), None);
    }
}
