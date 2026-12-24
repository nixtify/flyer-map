//! One command, from asking to done: build the caller's context, judge, apply what was decided, count the Läufe again. This is what the server
//! runs for every command, and what a device runs to show its own edits before the server has answered.
use crate::{
    answer::{Reason, Verdict, Why},
    blatt::BlattId,
    caller::Caller,
    clock::ClockState,
    command::Body,
    event::Event,
    ids::LaufId,
    judge::{judge, No},
    limits::Limits,
    model::Lauf,
    rights::{lets_guests_in, Ctx},
    state::{apply_event, Sheets},
    world::World,
};
use fm_rights::{Action, AktionId, OrgId};
use std::collections::BTreeMap;

/// The Aktion a command is for, and the bounds the host has set for it.
#[derive(Clone, Debug)]
pub struct Frame {
    pub org: OrgId,
    pub aktion: AktionId,
    pub limits: Limits,
}

/// What a command did.
#[derive(Clone, Debug, PartialEq)]
pub struct Handled {
    pub verdict: Verdict,
    /// What happened, in order. Empty when the command was refused or changed nothing.
    pub events: Vec<Event>,
    /// The command changed who may read a Gebiet: whoever held it may have to start over from a snapshot.
    pub rights_moved: bool,
}

impl Handled {
    fn refused(reason: Reason) -> Handled {
        Handled { verdict: Verdict::rejected(reason), events: Vec::new(), rights_moved: false }
    }
}

/// How many houses more (or fewer) each Lauf has done. Every event is looked at once, before and after it is applied: an edit that arrives twice or
/// loses its race changes nothing, and a mark handed to another Gebiet still counts for the Lauf it was made in.
#[derive(Default)]
struct Done(BTreeMap<LaufId, i64>);

impl Done {
    fn add(&mut self, sheets: &impl Sheets, event: &Event, by: i64) {
        let Some(sheet) = event.sheet().and_then(|blatt| sheets.get(blatt)) else { return };
        let keys = match event {
            Event::MarkSet { key, .. } => std::slice::from_ref(key),
            Event::MarksRemoved { keys, .. } | Event::HandedOver { keys, .. } => keys,
            _ => return,
        };
        for lauf in keys.iter().filter_map(|key| sheet.counts_for(key)) {
            *self.0.entry(lauf.clone()).or_default() += by;
        }
    }

    fn events(self, world: &World) -> Vec<Event> {
        let changed = self.0.into_iter().filter(|(_, n)| *n != 0).filter_map(|(id, n)| Some((world.laeufe.get(&id)?, n)));
        changed
            .map(|(l, n)| Event::LaufSet { lauf: Lauf { houses: l.houses.saturating_add_signed(n as i32), rev: l.rev + 1, ..l.clone() }, moved: false })
            .collect()
    }
}

/// Do one command of `caller` at server time `now` (ms), or refuse it. All or nothing: a refused command changed nothing.
///
/// `Err(blatt)`: that sheet is needed and not held. Nothing changed; load it and call again.
pub fn handle(
    world: &mut World,
    sheets: &mut impl Sheets,
    frame: &Frame,
    caller: &Caller,
    clock: &mut ClockState,
    now: u64,
    body: &Body,
) -> Result<Handled, BlattId> {
    if !caller.is_valid() {
        return Ok(Handled::refused(Reason::Forbidden { why: Why::NoGrant }));
    }
    let cx = Ctx::new(&frame.org, &frame.aktion, caller, world, now, &frame.limits);
    let cx = match body {
        Body::Marks { blatt, .. } => cx.handing_in(caller, world, blatt, Action::Mark),
        Body::Note { note } => cx.handing_in(caller, world, &note.blatt, Action::Annotate),
        _ => cx,
    };
    if let Err(reason) = cx.enter() {
        return Ok(Handled::refused(reason));
    }
    let mut judged = match judge(world, sheets, &cx, clock, body) {
        Ok(judged) => judged,
        Err(No::Reason(reason)) => return Ok(Handled::refused(reason)),
        Err(No::Sheet(blatt)) => return Err(blatt),
    };
    let mut done = Done::default();
    for event in &mut judged.events {
        // the guests of a Lauf come and go with it (a new one too: whoever holds its access already has not been told of its Gebiet)
        let flips = |lauf: &Lauf| world.laeufe.get(&lauf.id).is_some_and(lets_guests_in) != lets_guests_in(lauf);
        match event {
            Event::LaufSet { lauf, moved } => {
                *moved = flips(lauf);
                judged.rights_moved |= *moved;
            }
            Event::LaufEnded { lauf } => judged.rights_moved |= flips(lauf),
            _ => {}
        }
        done.add(sheets, event, -1);
        apply_event(world, sheets, &caller.principal, event);
        done.add(sheets, event, 1);
    }
    for event in done.events(world) {
        apply_event(world, sheets, &caller.principal, &event);
        judged.events.push(event);
    }
    let verdict = Verdict::Accepted { applied: judged.applied, stale: judged.stale, refused: judged.refused, orphans: judged.orphans };
    Ok(Handled { verdict, events: judged.events, rights_moved: judged.rights_moved })
}
