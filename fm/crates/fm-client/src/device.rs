//! The device's side of one Aktion: its state, and what a person does to it.
use crate::{
    pending::{of_world, Looking, Overlay},
    stored::{StoredBase, StoredOutbox},
    turns::Turns,
    Config,
};
use fm_domain::{
    clock::{decode_clock, encode_clock, tick, ClockState},
    handle,
    judge::{validate, SERVER},
    note::{clean_pin, clean_text, is_note_key, Flag, Pin},
    BlattId, Body, Caller, Command, CommandId, Ctx, Entry, Frame, Key, LaufId, MarkIn, NoteId, NoteIn, Reason, Status, World,
};
use fm_protocol::{ClientMsg, Online};
use fm_rights::Action;
use std::collections::{BTreeMap, BTreeSet};

/// What the host is to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Open the channel, in place of one that is still open; say [`Device::connected`] when it is open and [`Device::disconnected`] when it fails or closes.
    Connect,
    Send(ClientMsg),
    /// Hand in what was done before the person lost their access, without the channel (it is closed to them): push it over HTTP and hand the answers to
    /// [`Device::handed_in`]. What is not answered is handed in again after a while.
    HandIn(Vec<Command>),
    /// Fetch the snapshot; hand it to [`Device::got_snapshot`]. What is not brought is asked for again after a while.
    FetchSnapshot,
    /// Fetch a sheet; hand it to [`Device::got_sheet`].
    FetchSheet(BlattId),
    /// The outbox changed: store [`Device::outbox`] now.
    SaveOutbox,
    /// The confirmed copy changed: store [`Device::base`] soon.
    SaveBase,
    Tell(Notice),
}

/// What the person is to know.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// A command was refused for good; what it showed is gone from the view. `body` is what was asked, so that the person can be told what.
    Rejected { cid: CommandId, body: Body, reason: Reason },
    /// One mark of a batch was refused on its own.
    Refused { blatt: BlattId, key: Key, reason: Reason },
    /// The server speaks another version of the protocol: the app must be updated. Edits are kept.
    Update,
    /// The person may no longer enter this Aktion.
    Shut,
    /// The server has used up its day: edits are kept and sent later.
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Link {
    /// Not connected; try again at `retry_at`.
    Down { retry_at: u64 },
    /// The channel is being opened.
    Opening,
    /// It is open and the server has not greeted yet.
    Connecting,
    /// Greeted, and waiting for a snapshot before the feed can start.
    Greeted,
    /// The feed runs.
    Live,
}

/// Whether anything is left to the person here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Door {
    Open,
    /// Nothing is; what was not sent yet is being handed in, since `at` ([`Do::HandIn`]).
    HandingIn {
        at: u64,
    },
    Shut,
}

/// A sheet on its way: where the copy ended when it was asked for, and the entries about it that came since.
#[derive(Clone, Debug)]
pub(crate) struct Opening {
    pub since: u64,
    pub kept: Vec<Entry>,
    /// The person might not read the notes for a while meanwhile, until the copy had this position (or still may not): what was written then was not told
    /// to them, and a page from before does not hold it.
    pub gap: Option<u64>,
}

pub struct Device {
    pub(crate) frame: Frame,
    pub(crate) me: Caller,
    /// The name of this device in its stamps and command ids.
    pub(crate) node: String,
    pub(crate) config: Config,
    pub(crate) base: StoredBase,
    pub(crate) out: StoredOutbox,
    pub(crate) overlay: Overlay,
    pub(crate) turns: Turns,
    /// The world with the pending world commands judged ahead.
    pub(crate) seen: World,
    /// Sheets that are being fetched, and the entries about them that came meanwhile.
    pub(crate) opening: BTreeMap<BlattId, Opening>,
    /// What was asked of the host and not answered, and when: `None` is the snapshot.
    pub(crate) asked: BTreeMap<Option<BlattId>, u64>,
    pub(crate) link: Link,
    /// How long it waited before the last try (ms); 0 since the feed ran.
    pub(crate) wait: u64,
    pub(crate) fresh: bool,
    pub(crate) pace_ms: u32,
    /// Server time minus device time.
    pub(crate) offset: i64,
    pub(crate) last_slot: u64,
    /// Nothing is sent before this time (the server asked for patience).
    pub(crate) hold_until: u64,
    /// What was sent and not answered must be sent again (after a reconnect, or after the server could not store it).
    pub(crate) resend: bool,
    /// When the oldest command that is still unanswered was (last) sent.
    pub(crate) sent_at: u64,
    pub(crate) online: Vec<Online>,
    pub(crate) door: Door,
    /// The ended Lauf houses are being added to ([`Device::add_to`]).
    pub(crate) adding: Option<LaufId>,
    /// Another tab leads (`tabs.rs`): the outbox as it last kept it, with what it was told since.
    pub(crate) theirs: Option<StoredOutbox>,
}

impl Device {
    /// A device for `me` in the Aktion of `frame`. `node` names the device (1 to 40 characters of an id); `base` and `out` are what was stored
    /// when the app last ran, if anything.
    pub fn new(frame: Frame, me: Caller, node: &str, config: Config, base: Option<StoredBase>, out: Option<StoredOutbox>, now: u64) -> Device {
        let fresh = base.is_none();
        let out = out.unwrap_or_default();
        let mut device = Device {
            overlay: Overlay::of(&out),
            turns: Turns::default(),
            link: Link::Down { retry_at: now },
            wait: 0,
            frame,
            me,
            node: node.to_string(),
            config,
            base: base.unwrap_or_default(),
            out,
            seen: World::default(),
            opening: BTreeMap::new(),
            asked: BTreeMap::new(),
            fresh,
            pace_ms: 4_000,
            offset: 0,
            last_slot: 0,
            hold_until: 0,
            resend: false,
            sent_at: 0,
            online: Vec::new(),
            door: Door::Open,
            adding: None,
            theirs: None,
        };
        // (what an app of before kept, until the server says it anew: whoever held a Gebiet marks on in it, also without a network)
        device.base.world.bring_up_to_date();
        device.look_ahead(now);
        device
    }

    /// The server's clock, as far as this device knows it.
    pub fn server_time(&self, now: u64) -> u64 {
        now.saturating_add_signed(self.offset)
    }

    /// The next stamp of this device.
    fn stamp(&mut self, now: u64) -> fm_domain::OpId {
        let last = self.out.clock.as_ref().and_then(|c| decode_clock(c.as_str())).map_or((0, 0), |c| (c.wall, c.counter));
        // under its own name, whoever kept the clock before: two tabs never give the same stamp
        let state = ClockState { wall: last.0, counter: last.1, node: self.node.clone() };
        let next = encode_clock(&tick(&state, self.server_time(now)));
        self.out.clock = Some(next.clone());
        next
    }

    pub(crate) fn ctx(&self, now: u64) -> Ctx<'_> {
        Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, &self.seen, self.server_time(now), &self.frame.limits)
    }

    /// Judge the pending world commands ahead of the server, on a copy of the confirmed world. A command the rules refuse now simply does not
    /// show; whether it stands is the server's to say.
    pub(crate) fn look_ahead(&mut self, now: u64) {
        let mut seen = self.base.world.clone();
        let mut clock = ClockState { wall: 0, counter: 0, node: SERVER.into() };
        let pending = self.out.settling.iter().map(|(_, c)| c).chain(&self.out.inflight).chain(&self.out.queue);
        for command in pending.filter(|c| of_world(&c.body)) {
            let _ = handle(&mut seen, &mut Looking(&self.base.sheets), &self.frame, &self.me, &mut clock, self.server_time(now), &command.body);
        }
        self.seen = seen;
    }

    pub(crate) fn relay(&mut self) {
        let before = std::mem::replace(&mut self.overlay, Overlay::of(&self.out));
        self.turns.follow(&before.marks, &self.overlay.marks);
    }

    /// Set the status of houses and street pieces, all of them or none. Shows at once; goes to the server with the next beat. However many they
    /// are, the outbox is stored once: it is written whole each time.
    pub fn mark(&mut self, blatt: &BlattId, keys: &[Key], status: Status, now: u64) -> Result<Vec<Do>, Reason> {
        if !keys.iter().all(Key::is_wire_valid) {
            return Err(Reason::BadKey);
        }
        let cx = self.ctx(now);
        let (held, resource) = cx.sheet(&self.seen, blatt)?;
        if held.deleted {
            return Err(Reason::Deleted);
        }
        cx.require(Action::Mark, &resource)?;
        if resource.aufgabe.is_some_and(|aufgabe| !self.seen.rahmen.runs(aufgabe)) {
            return Err(Reason::AufgabeRuht);
        }
        // the Lauf the person is out with, if it is one of this sheet
        let here = |l: &&LaufId| self.seen.laeufe.get(*l).is_some_and(|x| x.blatt == *blatt);
        let added = self.adding_to().filter(here).cloned();
        let (nachtrag, lauf) = (added.is_some(), added.or_else(|| self.lauf().filter(here).cloned()));
        for key in keys {
            let mark = MarkIn { key: key.clone(), status, op: self.stamp(now), lauf: lauf.clone(), nachtrag };
            // (newer than all there is, so it lies on top: the many that wait already are not laid out again)
            self.overlay.mark(blatt, &mark);
            self.out.marks.entry(blatt.clone()).or_default().insert(key.clone(), mark);
        }
        if !keys.is_empty() {
            self.turns.one(blatt);
        }
        debug_assert_eq!(self.overlay.marks, Overlay::of(&self.out).marks, "laid on top is laid out anew");
        Ok(vec![Do::SaveOutbox])
    }

    /// Write, change or delete a note (with `pin`, a Sondermarker). `id` is `None` for a new one; the id it got is
    /// returned.
    #[allow(clippy::too_many_arguments)]
    pub fn note(
        &mut self,
        id: Option<NoteId>,
        blatt: &BlattId,
        key: &Key,
        flag: Option<Flag>,
        text: &str,
        pin: Option<&Pin>,
        deleted: bool,
        now: u64,
    ) -> Result<(NoteId, Vec<Do>), Reason> {
        if !is_note_key(key.as_str()) {
            return Err(Reason::BadKey);
        }
        let text = clean_text(text);
        let pin = match pin {
            Some(p) if !deleted => Some(clean_pin(p, key.as_str(), &text)?),
            _ => None,
        };
        if !deleted && flag.is_none() && pin.is_none() && text.is_empty() {
            return Err(Reason::BadText);
        }
        let cx = self.ctx(now);
        let (held, resource) = cx.sheet(&self.seen, blatt)?;
        if held.deleted {
            return Err(Reason::Deleted);
        }
        cx.require(Action::Annotate, &resource)?;
        let rev = self.stamp(now);
        let id = id.unwrap_or_else(|| NoteId::new(rev.as_str()));
        self.out.notes.insert(id.clone(), NoteIn { id: id.clone(), key: key.clone(), blatt: blatt.clone(), flag, text, rev, deleted, pin });
        self.relay();
        Ok((id, vec![Do::SaveOutbox]))
    }

    /// Any other command (a Gebiet drawn, a Lauf started, …). It is judged ahead for the view and sent with the next beat; the id is how the
    /// answer will name it.
    pub fn act(&mut self, mut body: Body, now: u64) -> (CommandId, Vec<Do>) {
        body.happens_at(self.server_time(now));
        let mut dos = match &body {
            Body::Release { gebiet, .. } => self.out_no_more(gebiet),
            _ => Vec::new(),
        };
        let cid = self.line_up(body);
        self.relay();
        self.look_ahead(now);
        dos.push(Do::SaveOutbox);
        (cid, dos)
    }

    /// Would the rules take this command now, as far as this device knows? For telling the person at once (a Gebiet that overlaps another, a
    /// name that is taken); the server decides. A command about a sheet this device does not hold is not judged here.
    pub fn check(&self, body: &Body, now: u64) -> Result<(), Reason> {
        let mut world = self.seen.clone();
        let mut clock = ClockState { wall: 0, counter: 0, node: SERVER.into() };
        match handle(&mut world, &mut Looking(&self.base.sheets), &self.frame, &self.me, &mut clock, self.server_time(now), body) {
            Ok(handled) => match handled.verdict {
                fm_domain::Verdict::Rejected { reason } => Err(reason),
                fm_domain::Verdict::Accepted { .. } => Ok(()),
            },
            Err(_) => Ok(()),
        }
    }

    /// Start to hold the marks and notes of a Gebiet in one task (the person opened it).
    pub fn open(&mut self, blatt: &BlattId, now: u64) -> Vec<Do> {
        self.base.leaving.remove(blatt);
        if self.base.sheets.contains_key(blatt) || self.opening.contains_key(blatt) || validate::id(blatt.gebiet.as_str()).is_err() {
            return Vec::new();
        }
        if self.is_new(&blatt.gebiet) {
            self.await_news(blatt.clone());
            return Vec::new();
        }
        vec![self.fetch(blatt.clone(), now)]
    }

    /// Was this Gebiet drawn on this device, and the server has not said yet that it is there?
    pub(crate) fn is_new(&self, gebiet: &fm_domain::GebietId) -> bool {
        !self.base.world.gebiete.contains_key(gebiet) && self.seen.gebiete.contains_key(gebiet)
    }

    /// Let the marks and notes of a Gebiet go (it is no longer shown). Pending edits in it stay pending, and with them the sheet: how far the Gebiet is
    /// can only be told from both, the server has not counted them yet. Not for somebody to whom nothing here is left ([`Device::leave`]).
    pub fn close(&mut self, blatt: &BlattId) -> Vec<Do> {
        if self.door == Door::Open && self.overlay.marks.contains_key(blatt) && self.opened().contains(blatt) {
            self.base.leaving.insert(blatt.clone());
            return vec![Do::SaveBase];
        }
        self.let_go(blatt)
    }

    /// The sheets that were only waiting for what was done in them.
    pub(crate) fn let_settled_go(&mut self) -> Vec<Do> {
        let settled: Vec<_> = self.base.leaving.iter().filter(|b| !self.overlay.marks.contains_key(*b)).cloned().collect();
        settled.iter().flat_map(|blatt| self.let_go(blatt)).collect()
    }

    pub(crate) fn let_go(&mut self, blatt: &BlattId) -> Vec<Do> {
        let left = self.base.leaving.remove(blatt);
        self.opening.remove(blatt);
        self.asked.remove(&Some(blatt.clone()));
        self.base.with_notes.remove(blatt);
        if self.base.sheets.remove(blatt).is_none() {
            return if left { vec![Do::SaveBase] } else { Vec::new() };
        }
        self.turns.one(blatt);
        vec![Do::SaveBase]
    }

    /// The host asked for a sheet (or, with `None`, the snapshot) and the server said no. A sheet the person may not read is no longer asked
    /// for; without access to the Aktion the device stops. Any other failure needs no word: what was not brought is asked for again.
    pub fn refused(&mut self, what: Option<&BlattId>, reason: &Reason, now: u64) -> Vec<Do> {
        match (what, reason) {
            // a no from before the Gebiet became theirs, overtaken by the news that it did: it is asked for again on a later tick
            (Some(blatt), _) if self.readable(now).contains(blatt) => Vec::new(),
            (Some(blatt), Reason::Forbidden { .. } | Reason::NotFound) => {
                self.opening.remove(blatt);
                self.asked.remove(&Some(blatt.clone()));
                Vec::new()
            }
            // (a no that comes once the server has let the person in again is from before)
            (None, Reason::Forbidden { .. }) if self.asked.contains_key(&None) => self.leave(now),
            _ => Vec::new(),
        }
    }

    /// The sheets that are held or being fetched.
    pub fn opened(&self) -> BTreeSet<&BlattId> {
        self.base.sheets.keys().chain(self.opening.keys()).collect()
    }
}
