//! How far it is, as the search bar of a phone says it at rest: the Gebiet that matters now, or all of them together.
use super::overview::{houses, Progress};
use crate::ui::percent;
use fm_client::Device;
use fm_domain::{Action, Art, BlattId, Gebiet, GebietId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stand {
    /// The Gebiet meant and its name; `None`: all of them.
    pub gebiet: Option<(GebietId, String)>,
    pub percent: u32,
}

/// The Gebiet being worked in, else the only one the person marks in, else all together. `None` where there is no Gebiet at all.
pub fn stand(device: &Device, working: Option<&GebietId>, now: u64) -> Option<Stand> {
    let one = working.and_then(|g| device.world().gebiet(g)).or_else(|| only(device, now));
    match one {
        Some(g) => Some(Stand { gebiet: Some((g.id.clone(), g.name.clone())), percent: of(device, g).percent() }),
        None => total(device, now).map(|percent| Stand { gebiet: None, percent }),
    }
}

fn of(device: &Device, g: &Gebiet) -> Progress {
    Progress::of(&device.tally(&BlattId::own(&g.id)), houses(g))
}

fn alive(device: &Device) -> impl Iterator<Item = &Gebiet> {
    device.world().gebiete.values().filter(|h| !h.deleted).map(|h| &h.value)
}

fn only(device: &Device, now: u64) -> Option<&Gebiet> {
    let mut mine = alive(device).filter(|g| device.may(Action::Mark, &g.id, now));
    mine.next().filter(|_| mine.next().is_none())
}

/// How far all Gebiete the person may look into are together, in percent of their houses. (Of the others they see the outline, but not what is done
/// there.) The collecting areas count only for who sees nothing else.
pub fn total(device: &Device, now: u64) -> Option<u32> {
    let seen = || alive(device).filter(|g| device.may(Action::Read, &g.id, now));
    let give_out = seen().any(|g| g.art == Art::Austeilen);
    let counted: Vec<Progress> = seen().filter(|g| (g.art == Art::Austeilen) == give_out).map(|g| of(device, g)).collect();
    (!counted.is_empty()).then(|| percent(counted.iter().map(Progress::settled).sum(), counted.iter().map(|p| p.houses).sum()))
}

#[cfg(test)]
mod tests {
    use super::{of, stand};
    use crate::model::probe::{device, NOW};
    use fm_domain::GebietId;
    use fm_local::Persona;

    #[test]
    fn the_gebiet_worked_in_comes_first() {
        let d = device(Persona::Member);
        let there = GebietId::new("nordstadt");
        let s = stand(&d, Some(&there), NOW).expect("there are Gebiete");
        assert_eq!(s.gebiet, Some((there.clone(), "Nordstadt".to_string())));
        assert_eq!(s.percent, of(&d, d.world().gebiet(&there).expect("it is there")).percent());
        assert!(s.percent > 0);
    }

    #[test]
    fn with_several_gebiete_it_is_all_of_them() {
        // a member of Nord marks in two Gebiete
        let d = device(Persona::Member);
        let s = stand(&d, None, NOW).expect("there are Gebiete");
        let one = |id: &str| of(&d, d.world().gebiet(&GebietId::new(id)).expect("it is there"));
        let (north, slope) = (one("nordstadt"), one("am-hang"));
        assert_eq!((s.gebiet, s.percent), (None, crate::ui::percent(north.settled() + slope.settled(), north.houses + slope.houses)));
        // the Südviertel is on the map of a member of Nord, but how far it is there they do not know: it does not count as nothing done
        assert!(d.world().gebiet(&GebietId::new("suedviertel")).is_some() && s.percent > slope.percent());
    }

    #[test]
    fn the_only_one_is_named() {
        let mut d = device(Persona::Helper);
        assert_eq!(stand(&d, None, NOW).and_then(|s| s.gebiet), None, "a helper marks nowhere until a part is taken over");
        // the only part taken over
        let ost = GebietId::new("ost-1");
        d.act(fm_domain::Body::Collect { gebiet: ost.clone() }, NOW);
        assert_eq!(stand(&d, None, NOW).and_then(|s| s.gebiet).map(|g| g.0), Some(ost));
    }
}
