//! How far it is, as the search bar of a phone says it at rest: the Gebiet that matters now, or all of them together.
use super::overview::progress;
use fm_bilanz::Feed;
use fm_client::Device;
use fm_domain::{Action, Art, Aufgabe, Gebiet, GebietId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stand {
    /// The Gebiet meant and its name; `None`: all of them.
    pub gebiet: Option<(GebietId, String)>,
    /// `None`: this device cannot know it yet, and nothing is not said to be nothing done.
    pub percent: Option<u32>,
}

/// The Gebiet being worked in, else the only one the person marks in, else all together. `None` where there is no Gebiet at all.
pub fn stand(device: &Device, working: Option<&GebietId>, now: u64) -> Option<Stand> {
    let one = working.and_then(|g| device.world().gebiet(g)).or_else(|| only(device, now));
    match one {
        Some(g) => Some(Stand { gebiet: Some((g.id.clone(), g.name.clone())), percent: progress(device, g).map(|p| p.percent()) }),
        None => total(device, now).map(|percent| Stand { gebiet: None, percent: Some(percent) }),
    }
}

/// All together is counted as on the page "Fortschritt"; a single Gebiet as on its own page, in the lists and on the bench.
fn feed(device: &Device, aufgabe: Aufgabe) -> Feed<'_> {
    fm_bilanz::feed(device.world(), aufgabe, |blatt| device.known_tally(blatt))
}

fn alive(device: &Device) -> impl Iterator<Item = &Gebiet> {
    device.world().gebiete.values().filter(|h| !h.deleted).map(|h| &h.value)
}

fn only(device: &Device, now: u64) -> Option<&Gebiet> {
    let mut mine = alive(device).filter(|g| device.may(Action::Mark, &g.id, now));
    mine.next().filter(|_| mine.next().is_none())
}

/// How far all Gebiete together are, as far as it is known here. Collecting counts only for who may look into nothing else.
pub fn total(device: &Device, now: u64) -> Option<u32> {
    let gives_out = alive(device).any(|g| g.art == Art::Austeilen && device.may(Action::Read, &g.id, now));
    let feed = feed(device, if gives_out { Aufgabe::Verteilen } else { Aufgabe::Einsammeln });
    (feed.gesamt.houses > 0).then(|| feed.gesamt.percent())
}

#[cfg(test)]
mod tests {
    use super::stand;
    use crate::model::probe::{device, NOW};
    use fm_domain::{Aufgabe, CollectIn, GebietId, LaufId};
    use fm_local::Persona;

    #[test]
    fn the_gebiet_worked_in_comes_first() {
        let d = device(Persona::Member);
        let there = GebietId::new("nordstadt");
        let s = stand(&d, Some(&there), NOW).expect("there are Gebiete");
        assert_eq!(s.gebiet, Some((there.clone(), "Nordstadt".to_string())));
        assert!(s.percent > Some(0));
    }

    /// The page "Fortschritt" and the bar never say two numbers of one Gebiet (one collected in parts is counted there with its parts).
    #[test]
    fn a_gebiet_is_as_far_as_the_page_fortschritt_says() {
        let d = device(Persona::Admin);
        let mut lines = Vec::new();
        for aufgabe in [Aufgabe::Verteilen, Aufgabe::Einsammeln] {
            let feed = fm_bilanz::feed(d.world(), aufgabe, |blatt| d.known_tally(blatt));
            let single = feed.gebiete.into_iter().flat_map(|main| if main.teile.is_empty() { vec![main] } else { main.teile });
            // (what is given out can be collected in too: here its own task counts)
            lines.extend(single.filter(|line| line.gebiet.own() == aufgabe));
        }
        assert!(lines.len() > 4 && lines.iter().any(|l| l.gemeldet.is_some()), "one said to be done is among them");
        for line in lines {
            assert_eq!(stand(&d, Some(&line.gebiet.id), NOW).map(|s| s.percent), Some(line.stand.map(|p| p.percent())), "{}", line.gebiet.name);
        }
    }

    #[test]
    fn with_several_gebiete_it_is_all_of_them() {
        // a member of Nord marks in two Gebiete
        let d = device(Persona::Member);
        let s = stand(&d, None, NOW).expect("there are Gebiete");
        let feed = fm_bilanz::feed(d.world(), Aufgabe::Verteilen, |blatt| d.known_tally(blatt));
        assert_eq!((s.gebiet, s.percent), (None, Some(feed.gesamt.percent())));
        assert!(s.percent.is_some_and(|p| p > 0 && p < 100));
    }

    #[test]
    fn the_only_one_is_named() {
        let mut d = device(Persona::Helper);
        assert_eq!(stand(&d, None, NOW).and_then(|s| s.gebiet), None, "a helper marks nowhere until a part is taken over");
        // the only part taken over
        let ost = GebietId::new("ost-1");
        d.act(fm_domain::Body::Collect(CollectIn { gebiet: ost.clone(), lauf: LaufId::new("l"), persons: 1, at: None }), NOW);
        assert_eq!(stand(&d, None, NOW).and_then(|s| s.gebiet).map(|g| g.0), Some(ost));
    }
}
