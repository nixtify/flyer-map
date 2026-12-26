//! The rules. `judge` looks at a command, the caller's rights and the state, and says what happens: a list of events, or a reason why nothing does.
//! It changes nothing itself, so a refused command cannot leave anything half done; [`crate::handle`] applies what was decided.
//!
//! One module per kind of command. Each one: look at the shape, ask the rights ([`Ctx`]), look at the state, list the events.
mod cleanup;
mod collect;
mod fertig;
mod gebiet;
mod geometry;
mod gruppe;
mod lauf;
mod lauf_pflege;
mod marks;
mod notes;
mod rahmen;
pub mod validate;

pub use collect::takes_over;
pub(crate) use lauf::ended;
pub use lauf::{guest, may_add, may_join, RESUME_WITHIN_MS};

use crate::{
    answer::{Reason, Refused},
    blatt::BlattId,
    clock::{encode_clock, tick, ClockState, OpId},
    command::Body,
    event::Event,
    model::Counts,
    rights::Ctx,
    sheet::Sheet,
    state::Sheets,
    world::World,
};

/// Why `judge` did not decide.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    /// The command is refused; nothing happens.
    Reason(Reason),
    /// This sheet is needed and not held: load it and ask again.
    Sheet(BlattId),
}

impl From<Reason> for No {
    fn from(reason: Reason) -> No {
        No::Reason(reason)
    }
}

pub(crate) type J<T> = Result<T, No>;

/// What a command does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judged {
    pub events: Vec<Event>,
    /// Items that change the state.
    pub applied: u32,
    /// Items that were already there or lost the race to a newer one.
    pub stale: u32,
    /// Items of a batch refused on their own (the rest still happens).
    pub refused: Vec<Refused>,
    /// A Gebiet is deleted: what then hangs on it without an owner.
    pub orphans: Option<Counts>,
    /// The command changes who may read a Gebiet (it is given to another Gruppe), or who may be in a Lauf.
    pub rights_moved: bool,
}

impl Judged {
    pub(crate) fn one(event: Event) -> Judged {
        Judged { events: vec![event], applied: 1, ..Judged::default() }
    }
    /// Nothing to do: the command says what already is.
    pub(crate) fn unchanged() -> Judged {
        Judged { stale: 1, ..Judged::default() }
    }
}

pub(crate) fn sheet<'s>(sheets: &'s impl Sheets, blatt: &BlattId) -> J<&'s Sheet> {
    sheets.get(blatt).ok_or_else(|| No::Sheet(blatt.clone()))
}

/// The stamps that remove things. What was stamped before the server's own time is removed with one stamp of the server's clock. What is stamped
/// later than that (a device whose clock runs ahead, within the bound that is allowed) is removed with a stamp just after its own, and the
/// server's clock is not moved by it: one fast phone must not make a whole clean-up win against the honest edits of the next minutes.
pub(crate) struct Removal {
    usual: OpId,
}

impl Removal {
    pub(crate) fn new(clock: &mut ClockState, now: u64) -> Removal {
        *clock = tick(clock, now);
        Removal { usual: encode_clock(clock) }
    }

    /// The stamp that removes what `op` stamped.
    pub(crate) fn of(&self, op: &OpId) -> OpId {
        if *op < self.usual {
            return self.usual.clone();
        }
        // the last counter of a millisecond is followed by the next millisecond
        const LAST: u32 = 36u32.pow(4) - 1;
        match op.decode() {
            Some(c) if c.counter < LAST => encode_clock(&ClockState { wall: c.wall, counter: c.counter + 1, node: SERVER.into() }),
            Some(c) => encode_clock(&ClockState { wall: c.wall + 1, counter: 0, node: SERVER.into() }),
            None => self.usual.clone(),
        }
    }
}

/// The node name of the server's clock.
pub const SERVER: &str = "srv";

/// Decide one command of a caller who may enter the Aktion. `clock` is the server's own clock (it stamps what it removes).
pub fn judge(world: &World, sheets: &impl Sheets, cx: &Ctx, clock: &mut ClockState, body: &Body) -> J<Judged> {
    match body {
        Body::Marks { blatt, marks } => marks::run(world, sheets, cx, blatt, marks),
        Body::Note { note } => notes::run(world, sheets, cx, note),
        Body::Rahmen { rahmen } => Ok(rahmen::set(world, cx, rahmen)?),
        Body::Gruppe { gruppe } => Ok(gruppe::upsert(world, cx, gruppe)?),
        Body::GruppeRemove { id, base_rev } => Ok(gruppe::remove(world, cx, id, *base_rev)?),
        Body::Gebiet { gebiet } => Ok(gebiet::upsert(world, cx, gebiet)?),
        Body::GebietRemove { id, base_rev } => gebiet::remove(world, sheets, cx, id, *base_rev),
        Body::Collect(input) => Ok(collect::take(world, cx, input)?),
        Body::Release { gebiet, at } => Ok(collect::leave(world, cx, gebiet, *at)?),
        Body::Fertig(input) => Ok(fertig::set(world, cx, input)?),
        Body::RunStart { run } => Ok(lauf::start(world, cx, run)?),
        Body::RunUpdate { id, persons, join, paused, at } => {
            Ok(lauf::update(world, cx, id, lauf::Update { persons: *persons, join: *join, paused: *paused, at: *at })?)
        }
        Body::RunEnd { id, at } => Ok(lauf::end(world, cx, id, *at)?),
        Body::RunResume { id, at } => Ok(lauf::resume(world, cx, id, *at)?),
        Body::RunEstimate { id, ran } => Ok(lauf::estimate(world, cx, id, *ran)?),
        Body::RunCorrect { id, seen, uhr, ended_at } => Ok(lauf::correct(world, cx, id, seen, uhr, *ended_at)?),
        Body::RunRename { id, name } => Ok(lauf_pflege::rename(world, cx, id, name.as_deref())?),
        Body::RunWithdraw { id, gilt } => lauf_pflege::withdraw(world, sheets, cx, id, *gilt),
        Body::RunRemove { id, gilt, ended_at } => lauf_pflege::remove(world, sheets, cx, id, *gilt, *ended_at),
        Body::Cleanup { gebiet, keys, expect } => cleanup::clean(world, sheets, cx, clock, gebiet, keys.as_deref(), *expect),
        Body::Move { from, to, keys } => cleanup::hand_over(world, sheets, cx, clock, from, to, keys),
        Body::MapPin { gebiet, base_rev, map } => Ok(gebiet::pin(world, cx, gebiet, *base_rev, map)?),
    }
}
