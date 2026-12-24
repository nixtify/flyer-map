//! What the card of the marker offers: the Gebiete the person may mark in, and for each how (with which Lauf).
use crate::{
    core::Core,
    model::{
        overview::{self, Progress},
        search,
    },
};
use fm_domain::{Action, Art, BlattId, GebietId, LaufId};

/// The Lauf under way in a Gebiet.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Run {
    pub id: LaufId,
    pub since: String,
    /// How many are out with it.
    pub out: usize,
    pub may_join: bool,
}

/// A Gebiet the person may mark in, as the card shows it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Spot {
    pub id: GebietId,
    pub name: String,
    pub percent: u32,
    pub run: Option<Run>,
    pub may_start: bool,
    /// A Lauf that ended within a day, to go on with (D1): its id and when it began.
    pub resume: Option<(LaufId, String)>,
}

impl Spot {
    /// What can be chosen for it besides "Ohne Lauf".
    pub fn has_choice(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.may_join) || self.startable() || (self.run.is_none() && self.resume.is_some())
    }

    /// A Lauf can be started here now.
    pub fn startable(&self) -> bool {
        self.run.is_none() && self.may_start
    }
}

pub(super) fn spots(core: Core) -> Vec<Spot> {
    let now = crate::core::now();
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    let mut v: Vec<Spot> = core
        .read(|i| {
            let world = i.device.world();
            world
                .gebiete
                .values()
                .filter(|h| !h.deleted && i.device.may(Action::Mark, &h.value.id, now))
                .map(|h| {
                    let g = &h.value;
                    let run = overview::running_in(world, &g.id).map(|l| {
                        let here = i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(&l.id)).count();
                        Run {
                            id: l.id.clone(),
                            since: overview::clock(l.started_at, offset),
                            out: here.max(usize::from(l.persons)),
                            may_join: i.device.may_join(&l.id, now),
                        }
                    });
                    let may_run = i.device.may(Action::StartRun, &g.id, now);
                    let resume = (run.is_none() && may_run)
                        .then(|| overview::resumable(world, &g.id, now).map(|l| (l.id.clone(), overview::clock(l.started_at, offset))))
                        .flatten();
                    Spot {
                        id: g.id.clone(),
                        name: g.name.clone(),
                        percent: Progress::of(&i.device.tally(&BlattId::own(&g.id)), overview::houses(g)).percent(),
                        run,
                        may_start: g.art == Art::Austeilen && may_run,
                        resume,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    // where a Lauf is under way first, then by name
    v.sort_by(|a, b| b.run.is_some().cmp(&a.run.is_some()).then_with(|| search::natural(&a.name, &b.name)));
    v
}

/// A Lauf can be started somewhere (as [`Spot::startable`], without all the card shows).
pub(super) fn may_start(core: Core) -> bool {
    let now = crate::core::now();
    core.read(|i| {
        let world = i.device.world();
        let busy: Vec<&BlattId> = overview::running(world).into_iter().map(|l| &l.blatt).collect();
        world.gebiete.values().filter(|h| !h.deleted && h.value.art == Art::Austeilen).any(|h| {
            let g = &h.value.id;
            i.device.may(Action::StartRun, g, now) && i.device.may(Action::Mark, g, now) && !busy.contains(&&BlattId::own(g))
        })
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{Run, Spot};
    use fm_domain::{GebietId, LaufId};

    fn spot(run: Option<bool>, may_start: bool) -> Spot {
        let run = run.map(|may_join| Run { id: LaufId::new("l"), since: "10:00".into(), out: 2, may_join });
        Spot { id: GebietId::new("g"), name: "G".into(), percent: 0, run, may_start, resume: None }
    }

    #[test]
    fn a_choice_is_offered_only_where_there_is_one() {
        assert!(spot(Some(true), false).has_choice(), "a Lauf one may be in: Mitmachen");
        assert!(!spot(Some(false), true).has_choice(), "a Lauf one may not be in, and no second one can start in the same Gebiet");
        assert!(spot(None, true).has_choice(), "no Lauf, may start one");
        assert!(!spot(None, false).has_choice(), "nothing to choose: straight to work");
        let ended = Spot { resume: Some((LaufId::new("l"), "9:00".into())), ..spot(None, false) };
        assert!(ended.has_choice(), "a Lauf of today to go on with (D1)");
    }

    #[test]
    fn the_flag_starts_a_lauf_only_where_none_runs() {
        assert!(spot(None, true).startable());
        assert!(!spot(Some(true), true).startable());
        assert!(!spot(None, false).startable());
    }
}
