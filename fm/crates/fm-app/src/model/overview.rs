//! The numbers the screens show about a Gebiet and the Läufe, worked out from the device's state.
use crate::text::t;
pub use fm_bilanz::{houses, Progress};
use fm_domain::{Art, BlattId, Gebiet, GebietId, Lauf, LaufStatus, World};
use fm_rights::Role;

/// How far a Gebiet is, for the lists and the map alike. `None` when this device cannot know: no map counted its houses yet, or the server
/// did not say.
pub fn progress(device: &fm_client::Device, g: &Gebiet) -> Option<Progress> {
    let houses = Some(houses(g)).filter(|n| *n > 0)?;
    counted(device, &BlattId::own(&g.id), houses)
}

/// How far one sheet with `houses` houses is ([`fm_bilanz::stand`]). `None`: the server did not say how its houses stand.
pub fn counted(device: &fm_client::Device, blatt: &BlattId, houses: u32) -> Option<Progress> {
    Some(fm_bilanz::stand(device.world(), blatt, &device.known_tally(blatt)?, houses))
}

/// The line under a Gebiet's name: its Gruppe (or what kind it is) and its size.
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
            touched: sonder,
            mit: vec![],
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

    /// In the try-out somebody said of "Ost 2" that all of it is done, and marked no house there.
    #[test]
    fn a_gebiet_said_to_be_done_as_a_whole_is_at_100_in_lists_and_on_the_map() {
        let now = 1_800_000_000_000;
        let mut local = fm_local::Local::new(fm_local::Persona::Admin, now);
        let mut device = fm_client::Device::new(fm_local::frame(), local.me().clone(), "dev", fm_client::Config::default(), None, None, now);
        device.connected();
        for said in local.connect(now) {
            device.frame(said, now);
        }
        device.got_snapshot(local.snapshot(now).expect("the Admin sees all"), now);
        let ost = device.world().gebiet(&GebietId::new("ost-2")).expect("in the try-out");
        let p = progress(&device, ost).expect("its houses are counted");
        assert_eq!((p.percent(), p.done, p.open()), (100, houses(ost), 0));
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
