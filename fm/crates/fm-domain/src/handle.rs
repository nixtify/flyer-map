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
    judge::{self, judge, No},
    key::Key,
    limits::Limits,
    model::Lauf,
    rights::{lets_guests_in, Ctx},
    state::{apply_event, Sheets},
    world::World,
};
use fm_rights::{Action, AktionId, OrgId};
use std::collections::{BTreeMap, BTreeSet};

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
    /// The command changed what people may do or see here: whoever held a Gebiet, or the notes in it, may have to start over from a snapshot.
    pub rights_moved: bool,
}

impl Handled {
    fn refused(reason: Reason) -> Handled {
        Handled { verdict: Verdict::rejected(reason), events: Vec::new(), rights_moved: false }
    }
}

/// What the marks of a command did to the Läufe: how many houses more (or fewer) each has done, and when somebody showed a sign in
/// it. Every event is looked at once, before and after it is applied: an edit that arrives twice or loses its race changes nothing, and a mark handed to another Gebiet still counts for the Lauf it was made in.
#[derive(Default)]
struct Done(BTreeMap<LaufId, (i64, Vec<u64>)>);

impl Done {
    fn count(&mut self, sheets: &impl Sheets, event: &Event, keys: &[Key], by: i64) {
        let Some(sheet) = event.sheet().and_then(|blatt| sheets.get(blatt)) else { return };
        for lauf in keys.iter().filter_map(|key| sheet.counts_for(key)) {
            self.0.entry(lauf.clone()).or_default().0 += by;
        }
    }

    fn sign(&mut self, event: &Event) {
        if let Event::MarkSet { lauf: Some(lauf), op, .. } = event {
            self.0.entry(lauf.clone()).or_default().1.extend(op.decode().map(|c| c.wall));
        }
    }

    fn events(self, world: &World, now: u64) -> Vec<Event> {
        let changed = |(id, (houses, signs)): (LaufId, (i64, Vec<u64>))| {
            let mut lauf = world.laeufe.get(&id)?.clone();
            // (a phone whose clock is ahead shows no sign of tomorrow)
            let woken = signs.into_iter().filter(|at| lauf.sign((*at).min(now))).count() > 0;
            let lauf = Lauf { houses: lauf.houses.saturating_add_signed(houses as i32), rev: lauf.rev + 1, ..lauf };
            (houses != 0 || woken).then_some(Event::LaufSet { lauf, moved: false })
        };
        self.0.into_iter().filter_map(changed).collect()
    }
}

/// The keys whose mark an event may change, as the sheet is before it.
fn keys_of(sheets: &impl Sheets, event: &Event) -> Vec<Key> {
    match event {
        Event::MarkSet { key, .. } => vec![key.clone()],
        Event::MarksRemoved { keys, .. } | Event::HandedOver { keys, .. } => keys.clone(),
        Event::LaufGilt { blatt, lauf, .. } | Event::LaufVerworfen { blatt, lauf, .. } => sheets.get(blatt).map(|s| s.keys_of(lauf)).unwrap_or_default(),
        _ => Vec::new(),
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
        // and with who may see it
        let flips = |lauf: &Lauf| {
            let old = world.laeufe.get(&lauf.id);
            old.is_some_and(lets_guests_in) != lets_guests_in(lauf) || old.is_some_and(|old| old.join != lauf.join)
        };
        // whoever collects along reads the notes there for as long as they do
        let along = |lauf: &Lauf| lauf.dabei().map(|m| m.wer.clone()).collect::<BTreeSet<_>>();
        let comes_or_leaves = |lauf: &Lauf| world.laeufe.get(&lauf.id).map(along).unwrap_or_default() != along(lauf);
        match event {
            Event::LaufSet { lauf, moved } => {
                *moved = flips(lauf);
                judged.rights_moved |= *moved || comes_or_leaves(lauf);
            }
            Event::LaufEnded { lauf } => judged.rights_moved |= flips(lauf) || comes_or_leaves(lauf),
            _ => {}
        }
        let keys = keys_of(sheets, event);
        done.count(sheets, event, &keys, -1);
        apply_event(world, sheets, &caller.principal, event);
        done.count(sheets, event, &keys, 1);
        done.sign(event);
    }
    for event in done.events(world, now) {
        apply_event(world, sheets, &caller.principal, &event);
        judged.events.push(event);
    }
    // Läufe everybody forgot are over. No clock of the server rings for that: the next command of anybody brings it to light.
    let forgotten: Vec<Event> = world.laeufe.values().filter_map(|l| Some(judge::ended(l, l.forgotten(now)?))).collect();
    for event in forgotten {
        judged.rights_moved |=
            matches!(&event, Event::LaufEnded { lauf } if world.laeufe.get(&lauf.id).is_some_and(|old| lets_guests_in(old) || old.dabei().next().is_some()));
        apply_event(world, sheets, &caller.principal, &event);
        judged.events.push(event);
    }
    let verdict = Verdict::Accepted { applied: judged.applied, stale: judged.stale, refused: judged.refused, orphans: judged.orphans };
    Ok(Handled { verdict, events: judged.events, rights_moved: judged.rights_moved })
}
