//! The device's side of the channel: connecting, the feed, sending on the beat, catching up, starting over.
use crate::device::{Device, Do, Door, Link, Notice, Opening};
use crate::pending::of_world;
use crate::stored::FORM;
use fm_domain::{apply, Answer, BlattId, Body, Entry, Event, Reason, Sheet, Verdict};
use fm_protocol::{ClientMsg, ProtocolError, ServerMsg, SheetPage, Snapshot, MAX_COMMANDS};
use fm_rights::{AccessSet, Action, GebietId};
use std::collections::BTreeSet;

/// A fetch that was not answered within this time is asked for again.
const ASK_AGAIN_MS: u64 = 15_000;
/// Commands that were sent and not answered within this time are sent again (the server may have lost the beat they were in).
const SEND_AGAIN_MS: u64 = 20_000;

impl Device {
    /// The channel is open. (The server speaks first.)
    pub fn connected(&mut self) -> Vec<Do> {
        self.link = Link::Connecting;
        Vec::new()
    }

    /// The channel closed, or could not be opened. What was sent and not answered will be sent again.
    pub fn disconnected(&mut self, now: u64) -> Vec<Do> {
        // longer after every try that did not lead to the feed: also when the channel opens and what follows does not fit
        self.wait = (self.wait * 2).clamp(self.config.retry_ms, self.config.retry_max_ms);
        if self.link == Link::Opening {
            // no network, or the door is shut: a browser does not say which. The snapshot is refused with a reason, so it is asked for along with the
            // next try.
            self.asked.entry(None).or_insert(0);
        }
        self.link = Link::Down { retry_at: now + self.wait };
        self.online.clear();
        Vec::new()
    }

    /// The feed runs: the next loss of the channel is a new one.
    fn live(&mut self) {
        self.link = Link::Live;
        self.wait = 0;
    }

    fn ask_snapshot(&mut self, now: u64) -> Vec<Do> {
        self.link = Link::Greeted;
        self.base.stale = true;
        self.asked.insert(None, now);
        vec![Do::SaveBase, Do::FetchSnapshot]
    }

    /// Whether the copy was cut by the rights the person has now. Not when they were changed, however long ago, nor when one of them ran out: then
    /// nothing held is known to be theirs to see.
    fn cut_right(&self, now: u64) -> bool {
        self.me.access.active(self.server_time(now)).eq(&self.base.access.grants)
    }

    /// Time passes. Call this about once a second, and whenever the person did something.
    pub fn tick(&mut self, now: u64) -> Vec<Do> {
        match self.door {
            Door::Open => {}
            Door::HandingIn { at } if now.saturating_sub(at) >= ASK_AGAIN_MS && now >= self.hold_until => return self.hand_in(now),
            _ => return Vec::new(),
        }
        let mut out = self.let_settled_go();
        // a right ran out: what it let the person see goes, whether or not the server has anything to tell
        if self.link == Link::Live && !self.cut_right(now) {
            out.extend(self.ask_snapshot(now));
        }
        if let Link::Down { retry_at, .. } = self.link {
            if now >= retry_at {
                self.link = Link::Opening;
                out.push(Do::Connect);
                // the question whether anything is left to them here is asked until it is answered, also while no channel opens
                if let Some(at) = self.asked.get_mut(&None).filter(|at| now.saturating_sub(**at) >= ASK_AGAIN_MS) {
                    *at = now;
                    out.push(Do::FetchSnapshot);
                }
            }
            return out;
        }
        out.extend(self.ask_for_settled(now));
        // what the host was asked to fetch and did not bring
        for (what, at) in self.asked.iter_mut().filter(|(_, at)| now.saturating_sub(**at) >= ASK_AGAIN_MS) {
            *at = now;
            out.push(what.clone().map_or(Do::FetchSnapshot, Do::FetchSheet));
        }
        // (what another tab sends is its own to repeat)
        if self.link != Link::Live || now < self.hold_until || !self.leads() {
            return out;
        }
        // the beat: everybody sends when the server's clock passes a multiple of the pace
        let slot = self.server_time(now) / u64::from(self.pace_ms.max(1));
        let commands = if slot > self.last_slot { self.gather() } else { Vec::new() };
        self.last_slot = self.last_slot.max(slot);
        // A command about the world decides what the edits around it may do (a Gebiet taken over, or given back). The server can lose a beat before it
        // is stored, and must then not hear the later half alone: what is not answered goes along, in order and in the same frame (as far as one
        // holds it). What it did hear happens once.
        let decides = !commands.is_empty() && self.out.inflight.iter().chain(&commands).any(|c| of_world(&c.body));
        let late = now.saturating_sub(self.sent_at) >= SEND_AGAIN_MS;
        let again = std::mem::take(&mut self.resend) || decides || late || self.out.inflight.is_empty();
        let from = if again { 0 } else { self.out.inflight.len() };
        if again {
            self.sent_at = now;
        }
        let new = !commands.is_empty();
        self.out.inflight.extend(commands);
        out.extend(self.out.inflight[from..].chunks(MAX_COMMANDS).map(|c| Do::Send(ClientMsg::Commands { commands: c.to_vec() })));
        if new {
            out.push(Do::SaveOutbox);
        }
        out
    }

    /// Nothing is left to the person here. What they did and nobody has heard of is handed in first: a guest may have been without a network when the
    /// Lauf ended.
    pub(crate) fn leave(&mut self, now: u64) -> Vec<Do> {
        self.link = Link::Down { retry_at: u64::MAX };
        self.online.clear();
        // from here on nothing more is done: it would never be sent
        self.me.access = AccessSet::default();
        // nor is anything kept that was only held on for what is on its way
        let left: Vec<_> = self.base.leaving.iter().cloned().collect();
        let mut out: Vec<_> = left.iter().flat_map(|blatt| self.let_go(blatt)).collect();
        out.extend(self.hand_in(now));
        out
    }

    pub(crate) fn hand_in(&mut self, now: u64) -> Vec<Do> {
        // (another tab does that)
        if !self.leads() {
            self.door = Door::Shut;
            return vec![Do::Tell(Notice::Shut)];
        }
        if self.out.inflight.is_empty() {
            let commands = self.gather();
            self.out.inflight.extend(commands);
        }
        if self.out.inflight.is_empty() {
            self.door = Door::Shut;
            return vec![Do::Tell(Notice::Shut)];
        }
        self.door = Door::HandingIn { at: now };
        vec![Do::HandIn(self.out.inflight.iter().take(MAX_COMMANDS).cloned().collect()), Do::SaveOutbox]
    }

    /// The answers to what was handed in. `None`: it is not even heard any more; it stays in the outbox, should the person be let in again.
    pub fn handed_in(&mut self, answers: Option<Vec<Answer>>, now: u64) -> Vec<Do> {
        if !matches!(self.door, Door::HandingIn { .. }) {
            return Vec::new();
        }
        let Some(answers) = answers else {
            self.door = Door::Shut;
            return vec![Do::Tell(Notice::Shut)];
        };
        let before = self.out.inflight.len();
        let mut out = self.frame(ServerMsg::Answers { answers, head: self.base.cursor }, now);
        // what could not be stored is handed in again after a while
        if !std::mem::take(&mut self.resend) && self.out.inflight.len() < before {
            out.extend(self.hand_in(now));
        }
        out
    }

    /// A frame from the server.
    pub fn frame(&mut self, msg: ServerMsg, now: u64) -> Vec<Do> {
        match msg {
            // a channel that was opening while the door was shut: it is, until the app is started again
            ServerMsg::Hello { .. } if self.door != Door::Open => Vec::new(),
            ServerMsg::Hello { head, floor, server_now, pace_ms, you, sight } => {
                self.fresh |= you.principal != self.me.principal;
                self.me = fm_domain::Caller::new(you.principal, you.access);
                self.offset = server_now as i64 - now as i64;
                self.pace_ms = pace_ms;
                self.last_slot = server_now / u64::from(pace_ms.max(1));
                let old = self.base.sight < sight || self.base.form < FORM;
                // a device that has nothing, or is behind what is kept, or ahead of what ever was, starts from a snapshot
                if self.fresh || self.base.stale || !self.cut_right(now) || old || self.base.cursor < floor || self.base.cursor > head {
                    return self.ask_snapshot(now);
                }
                self.live();
                self.asked.remove(&None);
                self.resend = self.leads() && !self.out.inflight.is_empty();
                let mut out = self.subscribe();
                // (an app that was killed while a sheet was on its way)
                out.extend(self.notes_come_or_go(now));
                out
            }
            ServerMsg::Entries { from, .. } if from > self.base.cursor => {
                // a gap (while a snapshot is awaited the feed starts from that anyway)
                if self.link == Link::Live {
                    self.subscribe()
                } else {
                    Vec::new()
                }
            }
            ServerMsg::Entries { entries, head, .. } => self.entries(entries, head, now),
            // (to what this tab sent while it still led: the one that leads now asks again)
            ServerMsg::Answers { .. } if !self.leads() => Vec::new(),
            ServerMsg::Answers { answers, head } => {
                let mut out = vec![Do::SaveOutbox];
                for answer in answers {
                    let Some(at) = self.out.inflight.iter().position(|c| c.cid == answer.cid) else { continue };
                    match answer.verdict {
                        Verdict::Accepted { refused, .. } => {
                            let mut command = self.out.inflight.remove(at);
                            if let Body::Marks { blatt, marks } = &mut command.body {
                                // newest index first, so that removing one does not move the others
                                for item in refused.iter().rev() {
                                    if (item.index as usize) < marks.len() {
                                        let gone = marks.remove(item.index as usize);
                                        out.push(Do::Tell(Notice::Refused { blatt: blatt.clone(), key: gone.key, reason: item.reason.clone() }));
                                    }
                                }
                            }
                            // it stays laid over the copy until the copy has reached the position of the answer
                            if head > self.base.cursor {
                                self.out.settling.push((head, command));
                            }
                        }
                        // not stored: it is sent again, under the same id
                        Verdict::Rejected { reason: Reason::Storage } => self.resend = true,
                        Verdict::Rejected { reason: Reason::Quota } => {
                            self.resend = true;
                            self.hold_until = now + self.config.quota_wait_ms;
                            out.push(Do::Tell(Notice::Later));
                        }
                        Verdict::Rejected { reason } => {
                            let command = self.out.inflight.remove(at);
                            out.push(Do::Tell(Notice::Rejected { cid: command.cid, body: command.body, reason }));
                        }
                    }
                }
                self.relay();
                self.look_ahead(now);
                out.extend(self.ask_for_settled(now));
                out
            }
            ServerMsg::Resync { .. } => self.ask_snapshot(now),
            ServerMsg::Presence { online } => {
                self.online = online;
                Vec::new()
            }
            ServerMsg::Progress { tallies } => {
                self.base.tallies.extend(tallies);
                Vec::new()
            }
            ServerMsg::Pace { pace_ms } => {
                self.pace_ms = pace_ms;
                Vec::new()
            }
            ServerMsg::Error { code: ProtocolError::Version } => {
                self.door = Door::Shut;
                vec![Do::Tell(Notice::Update)]
            }
            ServerMsg::Error { code: ProtocolError::Forbidden } => {
                // what the person holds here has changed, or ended: the snapshot is refused if nothing is left, else they go on with what they have
                self.asked.insert(None, now);
                vec![Do::FetchSnapshot]
            }
            // the server will close the channel; the device comes back
            ServerMsg::Error { .. } => Vec::new(),
        }
    }

    fn entries(&mut self, entries: Vec<Entry>, head: u64, now: u64) -> Vec<Do> {
        let mut world_changed = false;
        let (could_read, knew) = (self.readable(now), self.known(now));
        // the Lauf the person joined before the server knew it, or knew them in it (begun or joined on this device a moment ago): say it again
        let mut say_lauf = false;
        // The Gebiete drawn and opened on this device that begin in this delivery: all that ever happened in them is in it.
        let mut begun: BTreeSet<GebietId> = BTreeSet::new();
        for entry in entries.into_iter().filter(|e| e.seq > self.base.cursor) {
            say_lauf |= matches!(&entry.event, Event::LaufSet { lauf, .. } if self.is_news_of_mine(lauf));
            // a sheet that is being fetched: keep the entry until the page is here and says how far it reaches
            if let Some((blatt, opening)) = entry.event.sheet().and_then(|b| Some((b, self.opening.get_mut(b)?))) {
                opening.kept.push(entry.clone());
                // (one that is held and fetched again for its notes goes on being shown)
                if !self.base.sheets.contains_key(blatt) {
                    continue;
                }
            }
            world_changed |= entry.event.sheet().is_none();
            match &entry.event {
                // (what is handed over leaves one sheet and comes to another)
                Event::HandedOver { .. } => self.turns.all(),
                event => event.sheet().into_iter().for_each(|blatt| self.turns.one(blatt)),
            }
            if let Event::GebietSet { gebiet, .. } = &entry.event {
                if gebiet.rev == 1 && !self.base.world.gebiete.contains_key(&gebiet.id) {
                    // it starts empty: what is done in it follows
                    let asked = &self.asked;
                    for (blatt, _) in self.opening.extract_if(.., |b, _| b.gebiet == gebiet.id && !asked.contains_key(&Some(b.clone()))) {
                        begun.insert(gebiet.id.clone());
                        self.base.with_notes.insert(blatt.clone());
                        self.base.sheets.insert(blatt, Sheet::default());
                    }
                }
            }
            apply(&mut self.base.world, &mut self.base.sheets, &entry);
        }
        self.base.cursor = self.base.cursor.max(head);
        let mut out = vec![Do::SaveBase];
        if say_lauf && self.link == Link::Live {
            out.push(Do::Send(ClientMsg::Presence { lauf: self.out.lauf.clone() }));
        }
        let settling = self.out.settling.len();
        self.out.settling.retain(|(at, _)| *at > self.base.cursor);
        if self.out.settling.len() != settling {
            self.relay();
            out.push(Do::SaveOutbox);
            world_changed = true;
        }
        if world_changed {
            self.look_ahead(now);
            out.extend(self.follow());
            // what the person may read changed (a Gebiet went to another Gruppe): the device holds too much or was told too little, and
            // starts over. The server says so too, but that word is lost with a connection; this is not.
            // A sheet can also be ahead of the entries: fetched while the Gebiet was the person's, which came and went before the device heard.
            let can_read = self.readable(now);
            // (one that was changed since may have been somebody else's for a while)
            begun.retain(|id| self.base.world.gebiete.get(id).is_some_and(|h| h.value.rev == 1));
            let read_before = || can_read.iter().filter(|b| !begun.contains(&b.gebiet));
            // (whoever hears of a Gebiet only now, which has been there for a while, was never told of the Läufe it had;
            // also when it was deleted right after)
            let come = self.known(now).difference(&knew).any(|id| self.base.world.gebiete.get(id).is_some_and(|h| h.value.rev > 1));
            if come || !read_before().eq(&could_read) || self.any_unreadable(self.base.sheets.keys(), &can_read) {
                out.extend(self.ask_snapshot(now));
            } else {
                out.extend(self.notes_come_or_go(now));
            }
        }
        out.extend(self.ask_for_settled(now));
        out
    }

    /// Whoever begins to collect in a Gebiet may read what is written there, and no longer once they left. What they may no longer read goes at once;
    /// a sheet that came without the notes they may read now is fetched again. It asks how the sheets were cut, not what has just changed: they may
    /// have come and left in one delivery, or the app may have been killed before the sheet came.
    fn notes_come_or_go(&mut self, now: u64) -> Vec<Do> {
        let cx = fm_domain::Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, &self.base.world, self.server_time(now), &self.frame.limits);
        for (blatt, opening) in &mut self.opening {
            match self.base.world.gebiete.get(&blatt.gebiet).map(|h| cx.reads_notes(&h.value, blatt)) {
                Some(false) => opening.gap = Some(u64::MAX),
                Some(true) if opening.gap == Some(u64::MAX) => opening.gap = Some(self.base.cursor),
                _ => {}
            }
        }
        // (of a Gebiet that is not in the world, a deleted one, nothing changes any more)
        let known = self.base.sheets.keys().filter_map(|b| Some((b, &self.base.world.gebiete.get(&b.gebiet)?.value)));
        let (may, not): (Vec<_>, Vec<_>) = known.map(|(b, g)| (b.clone(), cx.reads_notes(g, b))).partition(|(_, reads)| *reads);
        for (blatt, _) in not {
            self.base.with_notes.remove(&blatt);
            if let Some(sheet) = self.base.sheets.get_mut(&blatt) {
                sheet.notes.clear();
            }
        }
        let missing: Vec<_> = may.into_iter().map(|(b, _)| b).filter(|b| !self.base.with_notes.contains(b) && !self.opening.contains_key(b)).collect();
        missing.into_iter().map(|b| self.fetch(b, now)).collect()
    }

    /// Hold a sheet as soon as the server says that its Gebiet is there. (There is nothing in it yet but what is done here, and the server would not
    /// know what is asked for.)
    pub(crate) fn await_news(&mut self, blatt: BlattId) {
        self.turns.one(&blatt);
        self.opening.insert(blatt, Opening { since: self.base.cursor, kept: Vec::new(), gap: None });
    }

    /// What is open and was not asked for: it was drawn here.
    fn unasked(&self) -> impl Iterator<Item = &BlattId> {
        self.opening.keys().filter(|b| !self.asked.contains_key(&Some((*b).clone())))
    }

    /// A Gebiet drawn here that is not waiting to be sent any more and did not begin before the device's eyes: the server knows what became of it.
    fn ask_for_settled(&mut self, now: u64) -> Vec<Do> {
        let settled: Vec<_> = self.unasked().filter(|b| !self.is_new(&b.gebiet)).cloned().collect();
        settled.into_iter().map(|b| self.fetch(b, now)).collect()
    }

    /// Ask for a sheet. What happens in it from here on is kept until it comes.
    pub(crate) fn fetch(&mut self, blatt: BlattId, now: u64) -> Do {
        self.opening.insert(blatt.clone(), Opening { since: self.base.cursor, kept: Vec::new(), gap: None });
        self.asked.insert(Some(blatt.clone()), now);
        Do::FetchSheet(blatt)
    }

    /// The sheets of the confirmed world the person may read. Deleted Gebiete count too: one that came to the person's Gruppe and was deleted while
    /// the device was away still brings the Läufe it had.
    pub(crate) fn readable(&self, now: u64) -> BTreeSet<BlattId> {
        let cx = fm_domain::Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, &self.base.world, self.server_time(now), &self.frame.limits);
        let gebiete = self.base.world.gebiete.values().map(|h| &h.value);
        gebiete
            .flat_map(|g| g.blaetter().into_iter().map(move |(_, blatt)| (g, blatt)))
            .filter(|(g, b)| cx.may_in(Action::Read, g, b))
            .map(|(_, b)| b)
            .collect()
    }

    /// The Gebiete of the confirmed world whose outline the person sees.
    fn known(&self, now: u64) -> BTreeSet<GebietId> {
        let cx = fm_domain::Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, &self.base.world, self.server_time(now), &self.frame.limits);
        self.base.world.gebiete.values().filter(|h| cx.knows(&h.value)).map(|h| h.value.id.clone()).collect()
    }

    /// Whether one of the sheets is of a Gebiet in the confirmed world and not among those the person may read.
    fn any_unreadable<'a>(&self, blaetter: impl IntoIterator<Item = &'a BlattId>, readable: &BTreeSet<BlattId>) -> bool {
        blaetter.into_iter().any(|b| self.base.world.gebiete.contains_key(&b.gebiet) && !readable.contains(b))
    }

    /// The snapshot the device asked for: the world as the server shows it now. Sheets that are held are fetched again (what the person may
    /// see can have changed); those of Gebiete that are gone or may no longer be read are dropped.
    pub fn got_snapshot(&mut self, snapshot: Snapshot, now: u64) -> Vec<Do> {
        self.asked.remove(&None);
        if !self.fresh && !self.base.stale {
            // only asked whether the door is shut, and it is not: what is held stands, and the feed goes on from there
            return Vec::new();
        }
        let holds = |access: &AccessSet| AccessSet::new(access.active(snapshot.server_now).cloned().collect());
        // cut by other rights than the channel was opened with: from before they changed, or they did and nobody said so. The next greeting names
        // the ones that hold; until then neither is known to be right.
        if snapshot.access.as_ref().is_some_and(|access| holds(access) != holds(&self.me.access)) {
            return if matches!(self.link, Link::Greeted | Link::Live) { self.disconnected(now) } else { Vec::new() };
        }
        // from before a Gebiet that begins in what the device heard meanwhile: it is told of that again, and the sheet is held as before
        let overtaken = snapshot.head < self.base.cursor;
        self.base.access = holds(&self.me.access);
        self.offset = snapshot.server_now as i64 - now as i64;
        (self.base.world, self.base.cursor, self.base.tallies, self.fresh) = (snapshot.world, snapshot.head, snapshot.tallies, false);
        (self.base.stale, self.base.sight, self.base.form) = (false, snapshot.sight, FORM);
        self.look_ahead(now);
        let cx = self.ctx(now);
        let readable = |b: &BlattId| self.base.world.gebiet(&b.gebiet).is_some_and(|gebiet| cx.may_in(Action::Read, gebiet, b));
        let again: Vec<_> = self.base.sheets.keys().chain(self.opening.keys()).filter(|b| readable(b)).cloned().collect();
        // (one that was asked for and is not in the snapshot is not the person's to see any more)
        let held = overtaken.then(|| self.base.sheets.keys().chain(self.opening.keys())).into_iter().flatten();
        let awaited: Vec<_> = held.chain(self.unasked()).filter(|b| !self.base.world.gebiete.contains_key(&b.gebiet)).cloned().collect();
        self.base.sheets.clear();
        self.turns.all();
        self.base.with_notes.clear();
        self.opening.clear();
        self.asked.clear();
        let mut out = vec![Do::SaveBase];
        out.extend(self.follow());
        // the feed starts from the snapshot, if the channel that was waiting for it is still there. If it closed meanwhile the device is not
        // connected, whatever arrives: it comes back on its own and then asks for the feed from here.
        if matches!(self.link, Link::Greeted | Link::Live) {
            self.live();
            self.resend = self.leads() && !self.out.inflight.is_empty();
            out.extend(self.subscribe());
        }
        for blatt in again {
            out.push(self.fetch(blatt, now));
        }
        for blatt in awaited {
            self.await_news(blatt);
        }
        out
    }

    /// The sheet the device asked for. The entries about it that came while it was fetched follow it, as far as the page did not
    /// already hold them.
    pub fn got_sheet(&mut self, page: SheetPage, now: u64) -> Vec<Do> {
        let (blatt, head, notes) = (page.blatt.clone(), page.head, page.notes);
        let mut sheet = Sheet::default();
        // Not kept, and what was asked for still comes (or is asked for again on a later tick): a page that is not one of ours, and one from before it
        // was asked for, the answer to an earlier question. What happened between that page and the question is not in `kept`.
        if self.opening.get(&blatt).is_none_or(|o| head < o.since) || !page.lay_over(&mut sheet) {
            return Vec::new();
        }
        let Some(Opening { kept, gap, .. }) = self.opening.remove(&blatt) else { return Vec::new() };
        self.asked.remove(&Some(blatt.clone()));
        // fetched while the person might read it, and overtaken by the news that they no longer may
        if self.base.cursor >= head && self.any_unreadable([&blatt], &self.readable(now)) {
            return Vec::new();
        }
        for entry in kept.iter().filter(|e| e.seq > head) {
            sheet.apply(&entry.by, &entry.event);
        }
        // the answer to an earlier question, from before the person's rights changed or ran out: no entry tells of that
        let cx = fm_domain::Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, &self.base.world, self.server_time(now), &self.frame.limits);
        let hidden = self.base.cursor == head && self.base.world.gebiete.get(&blatt.gebiet).is_some_and(|h| !cx.reads_notes(&h.value, &blatt));
        if hidden {
            sheet.notes.clear();
        }
        let notes = notes && !hidden;
        self.base.sheets.insert(blatt.clone(), sheet);
        self.turns.one(&blatt);
        if notes && gap.is_none_or(|gap| head >= gap) {
            self.base.with_notes.insert(blatt);
        } else {
            self.base.with_notes.remove(&blatt);
        }
        let mut out = vec![Do::SaveBase];
        // (cut by rights that may have changed since. Of its own moment, and of what is still to come, a page knows better than the device.)
        if self.base.cursor > head {
            out.extend(self.notes_come_or_go(now));
        }
        out
    }
}
