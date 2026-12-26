//! The app open in several tabs of one browser. One tab leads: it alone sends, and it alone writes the outbox and the copy kept on the device. The
//! others follow: they hear the server over a channel of their own, show the outbox the leader keeps, and leave what the person does with them
//! for it on the device ([`Untold`], a note of its own each time, so that it survives this tab, too). The leader takes a note in, stores its
//! outbox and removes the note. A leader that leaves notes lying (the browser froze its tab) is relieved. Who leads is for the host to settle,
//! with a lock only one tab can hold.
//!
//! The tab the person sees is to lead: a browser lets one in the background run once a minute, so it would send that late.
use crate::{
    device::{Device, Do, Door},
    stored::StoredOutbox,
};
use fm_domain::{clock::decode_clock, Body, Command, CommandId, OpId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How long a leader may leave a note lying before it is relieved.
const ANSWER_MS: u64 = 1_500;
/// While something waits to be sent, a follower asks this often whether the leader is still there.
const PROBE_MS: u64 = 5_000;

/// What the person did in a tab that does not lead (nothing: is anybody there?).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Untold {
    edits: StoredOutbox,
}

/// What another tab kept while it led.
impl From<StoredOutbox> for Untold {
    fn from(edits: StoredOutbox) -> Untold {
        Untold { edits }
    }
}

/// Every edit in the outbox, whatever became of it: the stamps of marks and notes, and the ids of commands.
fn ids(out: &StoredOutbox) -> (BTreeSet<OpId>, BTreeSet<CommandId>) {
    let commands = || out.settling.iter().map(|(_, c)| c).chain(&out.inflight).chain(&out.queue);
    let mut stamps: BTreeSet<OpId> = commands().flat_map(stamps_in).cloned().collect();
    stamps.extend(out.marks.values().flat_map(|m| m.values()).map(|m| m.op.clone()));
    stamps.extend(out.notes.values().map(|n| n.rev.clone()));
    (stamps, commands().map(|c| c.cid.clone()).collect())
}

fn stamps_in(command: &Command) -> Vec<&OpId> {
    match &command.body {
        Body::Marks { marks, .. } => marks.iter().map(|m| &m.op).collect(),
        Body::Note { note } => vec![&note.rev],
        _ => Vec::new(),
    }
}

impl StoredOutbox {
    /// Without the edits `other` knows.
    fn without(&self, other: &StoredOutbox) -> StoredOutbox {
        let (stamps, cids) = ids(other);
        let mut out = self.clone();
        out.settling.clear();
        out.lauf = None;
        out.inflight.retain(|c| !cids.contains(&c.cid));
        out.queue.retain(|c| !cids.contains(&c.cid));
        out.marks.values_mut().for_each(|marks| marks.retain(|_, m| !stamps.contains(&m.op)));
        out.marks.retain(|_, marks| !marks.is_empty());
        out.notes.retain(|_, n| !stamps.contains(&n.rev));
        out
    }

    /// Add the edits of `other` that are not in it yet.
    fn take_in(&mut self, other: &StoredOutbox) {
        let (stamps, cids) = ids(self);
        let new = |c: &&Command| !cids.contains(&c.cid);
        self.inflight.extend(other.inflight.iter().filter(new).cloned());
        self.queue.extend(other.queue.iter().filter(new).cloned());
        for (blatt, marks) in &other.marks {
            for (key, mark) in marks.iter().filter(|(_, m)| !stamps.contains(&m.op)) {
                let held = self.marks.entry(blatt.clone()).or_default();
                if held.get(key).is_none_or(|old| old.op < mark.op) {
                    held.insert(key.clone(), mark.clone());
                }
            }
        }
        for (id, note) in other.notes.iter().filter(|(_, n)| !stamps.contains(&n.rev)) {
            if self.notes.get(id).is_none_or(|old| old.rev < note.rev) {
                self.notes.insert(id.clone(), note.clone());
            }
        }
        // gathered here and already in a command there: that command brings it
        let sent: BTreeSet<OpId> = other.inflight.iter().chain(&other.queue).flat_map(stamps_in).cloned().collect();
        self.marks.values_mut().for_each(|marks| marks.retain(|_, m| !sent.contains(&m.op)));
        self.marks.retain(|_, marks| !marks.is_empty());
        self.notes.retain(|_, n| !sent.contains(&n.rev));
        self.keep_up(other);
    }

    /// The clock and the count of commands only go up, or a later edit would look like an earlier one.
    fn keep_up(&mut self, other: &StoredOutbox) {
        let time = |out: &StoredOutbox| out.clock.as_ref().and_then(|c| decode_clock(c.as_str())).map(|c| (c.wall, c.counter));
        if time(self) < time(other) {
            self.clock = other.clock.clone();
        }
        self.next_cid = self.next_cid.max(other.next_cid);
    }
}

impl Untold {
    pub fn edits(&self) -> &StoredOutbox {
        &self.edits
    }

    /// How many edits are in it.
    pub fn len(&self) -> usize {
        self.edits.waiting()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Device {
    /// Does this tab lead? A device that was never told otherwise does.
    pub fn leads(&self) -> bool {
        self.theirs.is_none()
    }

    /// From now on another tab leads. `kept` is the outbox as this tab last stored it, which is what the other one took over: only what is not in it is
    /// still to be handed on. `stored` is the outbox as it is on the device now. (A tab that was asleep hears late, and much may have happened since.)
    pub fn step_back(&mut self, kept: StoredOutbox, stored: StoredOutbox, now: u64) {
        self.resend = false;
        self.theirs = Some(kept);
        self.mirror(stored, now);
    }

    /// The leader stored its outbox: show that one, with what it was not told yet.
    pub fn mirror(&mut self, stored: StoredOutbox, now: u64) {
        if self.leads() {
            return;
        }
        let theirs = self.theirs.replace(stored.clone()).unwrap_or_default();
        let mine = self.out.without(&theirs);
        // an answered edit stays laid over this copy until this copy has it, too: it may be behind the leader's
        let mut out = stored.keeping(&self.out.settling, self.base.cursor);
        out.settling.retain(|(at, _)| *at > self.base.cursor);
        out.take_in(&mine);
        out.keep_up(&self.out);
        // the Lauf the person is out with is this tab's own: another one, asleep or only looked at, neither sends them out nor brings them back
        out.lauf = self.out.lauf.clone();
        self.out = out;
        self.relay();
        self.look_ahead(now);
    }

    /// This tab leads from now on. `stored` is the outbox as the last leader kept it.
    pub fn lead(&mut self, stored: StoredOutbox, now: u64) -> Vec<Do> {
        self.mirror(stored, now);
        self.theirs = None;
        self.resend = !self.out.inflight.is_empty();
        let mut out = vec![Do::SaveOutbox];
        out.extend(self.hand_in_late(now));
        out
    }

    /// The person was put out and this tab had closed its door: what comes to it now is handed in all the same.
    fn hand_in_late(&mut self, now: u64) -> Vec<Do> {
        let put_out = self.door == Door::Shut && self.me.access.grants.is_empty();
        if put_out && self.out.waiting() > 0 {
            return self.hand_in(now);
        }
        Vec::new()
    }

    /// A note lies on the device: what is done in this tab from now on comes after what is in it.
    pub fn heed(&mut self, note: &Untold) {
        self.out.keep_up(&note.edits);
    }

    /// What was done in another tab.
    pub fn take(&mut self, note: &Untold, now: u64) -> Vec<Do> {
        if !self.leads() {
            return Vec::new();
        }
        self.out.take_in(&note.edits);
        self.resend |= !note.edits.inflight.is_empty();
        self.relay();
        self.look_ahead(now);
        let mut out = vec![Do::SaveOutbox];
        out.extend(self.hand_in_late(now));
        out
    }

    /// What the person did here and the leader does not know.
    fn untold(&self) -> Option<Untold> {
        let theirs = self.theirs.as_ref()?;
        let note = Untold { edits: self.out.without(theirs) };
        (!note.is_empty()).then_some(note)
    }

    fn told(&mut self, note: &Untold) {
        if let Some(theirs) = &mut self.theirs {
            theirs.take_in(&note.edits);
        }
    }
}

/// What a follower does about its leader.
#[derive(Clone, Debug, PartialEq)]
pub enum Errand {
    /// Leave this on the device, as the note of this number.
    Leave(u64, Box<Untold>),
    /// Nobody takes the notes: take the leader's place.
    Relieve,
}

/// The errands of a follower: leave what is not told, and see to it that somebody takes it.
#[derive(Debug, Default)]
pub struct Errands {
    n: u64,
    /// The last note left and not taken yet.
    left: Option<(u64, Untold)>,
    /// Since when a note lies there.
    since: Option<u64>,
    asked_at: u64,
    relieved_at: u64,
}

impl Errands {
    /// A tab that just sat down: the lock may be its own in a moment, whatever the last leader said before it closed.
    pub fn seated(now: u64) -> Errands {
        Errands { relieved_at: now, ..Errands::default() }
    }

    fn leave(&mut self, note: Untold, now: u64) -> Errand {
        self.n += 1;
        self.left = Some((self.n, note.clone()));
        self.since.get_or_insert(now);
        self.asked_at = now;
        Errand::Leave(self.n, Box::new(note))
    }

    /// The person did something in this tab. The note holds everything the leader has not taken yet.
    pub fn hand_over(&mut self, device: &Device, now: u64) -> Option<Errand> {
        let note = device.untold()?;
        Some(self.leave(note, now))
    }

    /// Time passes. `shown`: the person sees this tab; one they do not see takes nothing over. `away`: the leader said that it is not seen, or can send
    /// nothing any more.
    pub fn tick(&mut self, device: &Device, shown: bool, away: bool, now: u64) -> Option<Errand> {
        if device.leads() || !shown || device.is_shut() {
            // a tab that was put away starts counting when it is looked at again; one that is out has nothing to lead
            self.since = None;
            // but what the device had no room for is held by this tab alone: it tries again, seen or not
            let again = self.left.is_none() && !device.is_shut() && now.saturating_sub(self.asked_at) >= ANSWER_MS;
            return if again { self.hand_over(device, now) } else { None };
        }
        // (the lock takes a moment to come)
        if away && now.saturating_sub(self.relieved_at) >= ANSWER_MS {
            (self.since, self.relieved_at) = (None, now);
            return Some(Errand::Relieve);
        }
        match self.since {
            Some(since) if now.saturating_sub(since) >= ANSWER_MS => {
                self.since = None;
                Some(Errand::Relieve)
            }
            Some(_) => None,
            None => self.hand_over(device, now).or_else(|| {
                let due = device.waiting() > 0 && now.saturating_sub(self.asked_at) >= PROBE_MS;
                due.then(|| self.leave(Untold::default(), now))
            }),
        }
    }

    /// The device had no room for the last note.
    pub fn not_left(&mut self) {
        self.left = None;
    }

    /// Before anything happens in this tab: a note that does not lie there any more (`lies`) was taken, though the word of it is still on its way. Else
    /// what is in it would be told once more, by the next note or by this tab when it leads, after the server may have said no to it.
    pub fn catch_up(&mut self, device: &mut Device, lies: impl FnOnce(u64) -> bool) {
        if let Some(n) = self.left.as_ref().map(|(n, _)| *n).filter(|n| !lies(*n)) {
            self.taken(device, n);
        }
    }

    /// The leader took a note of this tab.
    pub fn taken(&mut self, device: &mut Device, n: u64) {
        self.since = None;
        if let Some((_, note)) = self.left.take_if(|(left, _)| *left == n) {
            device.told(&note);
        }
    }
}
