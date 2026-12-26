//! A Sonderänderung: what one person puts right in a Gebiet that is distributed in, outside every Lauf. It is kept as a Lauf of its own (`Lauf::sonder`),
//! so that every mark says where it comes from; here is what makes it different from an outing.
use crate::{
    answer::Reason,
    model::{Lauf, LaufStatus},
    rights::Ctx,
    status::Status,
};
use fm_rights::{Action, Resource};

/// What it takes to begin one, or a Lauf.
pub(super) fn right(sonder: bool) -> Action {
    if sonder {
        Action::Sonderaenderung
    } else {
        Action::StartRun
    }
}

/// Whoever may begin one may end it. One's own can always be ended: also after the right to begin another was taken away.
pub(super) fn may_end(lauf: &Lauf, resource: &Resource, cx: &Ctx) -> Result<(), Reason> {
    if lauf.sonder && lauf.by == cx.principal {
        return Ok(());
    }
    cx.require(right(lauf.sonder), resource)
}

/// Its clock, its people and its guests are of an outing. A Sonderänderung has none: another one is begun instead.
pub(super) fn outing(lauf: &Lauf) -> Result<(), Reason> {
    if lauf.sonder {
        Err(Reason::BadValue)
    } else {
        Ok(())
    }
}

impl Lauf {
    /// Does a house that got this status in it count for it? Putting something right can also mean that a house is open again.
    pub fn counts(&self, status: Status) -> bool {
        self.sonder || status == Status::Completed
    }

    /// A Sonderänderung that ended without a single change: it is no part of any history.
    pub fn changed_nothing(&self) -> bool {
        self.sonder && self.status == LaufStatus::Ended && !self.touched
    }
}
