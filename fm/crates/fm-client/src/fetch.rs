//! What the device asks the server for besides the feed, a snapshot or the sheet of a Gebiet, and what it makes of the answer.
use crate::device::{Device, Do, Link, Opening};
use crate::stored::FORM;
use fm_domain::{BlattId, Sheet};
use fm_protocol::{SheetPage, Snapshot};
use fm_rights::{AccessSet, Action, GebietId};
use std::collections::BTreeSet;

impl Device {
    /// Hold a sheet as soon as the server says that its Gebiet is there. (There is nothing in it yet but what is done here, and the server would not
    /// know what is asked for.)
    pub(crate) fn await_news(&mut self, blatt: BlattId) {
        self.turns.one(&blatt);
        self.opening.insert(blatt, Opening { since: self.base.cursor, kept: Vec::new(), gap: None });
    }

    /// What is open and was not asked for: it was drawn here.
    pub(crate) fn unasked(&self) -> impl Iterator<Item = &BlattId> {
        self.opening.keys().filter(|b| !self.asked.contains_key(&Some((*b).clone())))
    }

    /// A Gebiet drawn here that is not waiting to be sent any more and did not begin before the device's eyes: the server knows what became of it.
    pub(crate) fn ask_for_settled(&mut self, now: u64) -> Vec<Do> {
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
    pub(crate) fn known(&self, now: u64) -> BTreeSet<GebietId> {
        let cx = fm_domain::Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, &self.base.world, self.server_time(now), &self.frame.limits);
        self.base.world.gebiete.values().filter(|h| cx.knows(&h.value)).map(|h| h.value.id.clone()).collect()
    }

    /// Whether one of the sheets is of a Gebiet in the confirmed world and not among those the person may read.
    pub(crate) fn any_unreadable<'a>(&self, blaetter: impl IntoIterator<Item = &'a BlattId>, readable: &BTreeSet<BlattId>) -> bool {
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
        // (one that was asked for, is not drawn here and is not in a snapshot that could know of it is not the person's to see any more)
        let held = overtaken.then(|| self.base.sheets.keys().chain(self.opening.keys())).into_iter().flatten();
        let drawn = self.opening.keys().filter(|b| self.is_new(&b.gebiet));
        let awaited: Vec<_> = held.chain(self.unasked()).chain(drawn).filter(|b| !self.base.world.gebiete.contains_key(&b.gebiet)).cloned().collect();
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
