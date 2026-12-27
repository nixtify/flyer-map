//! What the person sees: the confirmed copy with the pending edits laid over it.
use crate::{
    device::{Device, Door, Link},
    stored::{StoredBase, StoredOutbox},
};
use fm_domain::{BlattId, GebietId, Key, Mark, NoteId, Notiz, Sheet, Status, Tally, World};
use fm_protocol::Online;
use fm_rights::{Action, Capability};
use std::{borrow::Cow, collections::BTreeMap};

impl Device {
    /// The Lauf the person is out with on this device, while it is under way.
    pub fn lauf(&self) -> Option<&fm_domain::LaufId> {
        self.out.lauf.as_ref().filter(|l| self.seen.laeufe.get(*l).is_some_and(|x| x.status == fm_domain::LaufStatus::Active))
    }
    /// The ended Lauf that what is marked is added to ("nachtragen"), until the app is closed or it goes on.
    pub fn adding_to(&self) -> Option<&fm_domain::LaufId> {
        self.adding.as_ref().filter(|l| self.seen.laeufe.get(*l).is_some_and(|x| x.status == fm_domain::LaufStatus::Ended))
    }
    /// May the person add houses to this ended Lauf, and guess the time they took?
    pub fn may_add(&self, lauf: &fm_domain::LaufId, now: u64) -> bool {
        fm_domain::judge::may_add(&self.seen, &self.ctx(now), lauf).is_ok()
    }
    /// The world, with this device's pending commands judged ahead.
    pub fn world(&self) -> &World {
        &self.seen
    }
    /// Who the device works for, with the rights the server last told it.
    pub fn me(&self) -> &fm_domain::Caller {
        &self.me
    }
    /// The Aktion.
    pub fn aktion(&self) -> &fm_domain::Frame {
        &self.frame
    }
    /// The position of the log the confirmed copy has reached.
    pub fn cursor(&self) -> u64 {
        self.base.cursor
    }
    /// Is the feed running?
    pub fn is_live(&self) -> bool {
        self.link == Link::Live
    }
    /// Is nothing left to the person here, and what they did handed in as far as it was taken?
    pub fn is_shut(&self) -> bool {
        self.door == Door::Shut
    }
    /// Who is there.
    pub fn online(&self) -> &[Online] {
        &self.online
    }
    /// What is to be stored at once whenever [`crate::Do::SaveOutbox`] is said.
    pub fn outbox(&self) -> &StoredOutbox {
        &self.out
    }
    /// What is to be stored soon after [`crate::Do::SaveBase`] is said.
    pub fn base(&self) -> &StoredBase {
        &self.base
    }

    /// Edits of this device the server has not answered yet (gathered or sent).
    pub fn waiting(&self) -> usize {
        self.out.waiting()
    }

    /// How many things the host was asked to fetch and has not brought.
    pub fn asking(&self) -> usize {
        self.asked.len()
    }

    /// Whether guests can be let into this Lauf by a link of the person's.
    pub fn may_let_in(&self, lauf: &fm_domain::LaufId, now: u64) -> bool {
        fm_domain::judge::guest(&self.seen, &self.ctx(now), lauf).is_ok()
    }
    /// The same as the server knows it: a Lauf that was opened to guests here a moment ago is not open there yet, and a link would be refused.
    pub fn lets_in_already(&self, lauf: &fm_domain::LaufId, now: u64) -> bool {
        let world = &self.base.world;
        let cx = fm_domain::Ctx::new(&self.frame.org, &self.frame.aktion, &self.me, world, self.server_time(now), &self.frame.limits);
        fm_domain::judge::guest(world, &cx, lauf).is_ok()
    }

    /// May the person be in this Lauf (the rule the server asks before it tells the others)?
    pub fn may_join(&self, lauf: &fm_domain::LaufId, now: u64) -> bool {
        fm_domain::judge::may_join(&self.seen, &self.ctx(now), lauf).is_ok()
    }
    /// May the person do this to that Gebiet as such, its outline and name (as far as the device knows)? For offering or greying out; the server
    /// decides.
    pub fn may(&self, action: Action, gebiet: &GebietId, now: u64) -> bool {
        self.seen.gebiet(gebiet).is_some_and(|g| self.ctx(now).may(action, g))
    }
    /// May the person give that Gebiet to this Gruppe (or to none)? That takes the right to draw where it is and where it goes.
    pub fn may_give(&self, gebiet: &GebietId, to: Option<&fm_domain::GruppeId>, now: u64) -> bool {
        let cx = self.ctx(now);
        self.seen.gebiet(gebiet).is_some_and(|g| {
            let given = fm_domain::Gebiet { gruppe: to.cloned(), ring: Vec::new(), map: None, ..g.clone() };
            cx.may(Action::DrawArea, g) && cx.may(Action::DrawArea, &given)
        })
    }
    /// The same about what is worked in it in one task.
    pub fn may_in(&self, action: Action, blatt: &BlattId, now: u64) -> bool {
        self.seen.gebiet(&blatt.gebiet).is_some_and(|g| self.ctx(now).may_in(action, g, blatt))
    }

    /// Does the person hold this somewhere in the Aktion, as the lead of their Gruppe has switched it and with what follows from the state?
    pub fn holds(&self, capability: Capability, now: u64) -> bool {
        let cx = self.ctx(now);
        let held = cx.access.active(cx.now).any(|g| g.has(capability));
        held
    }
    /// Is taking a Gebiet over something this person can do here?
    pub fn takes_over(&self, now: u64) -> bool {
        fm_domain::judge::takes_over(&self.seen, &self.ctx(now))
    }

    /// The status of a house or street piece as the person sees it now.
    pub fn status(&self, blatt: &BlattId, key: &Key) -> Status {
        self.marked(blatt, key).unwrap_or(Status::Open)
    }

    /// The same, but `None` where the device cannot tell: nobody marked it here, and the sheet that would say so is not held. Whoever writes
    /// a status because of the one before asks this, or a guessed "open" would go out as a newer word than the true one.
    pub fn known_status(&self, blatt: &BlattId, key: &Key) -> Option<Status> {
        self.marked(blatt, key).or_else(|| self.holds_sheet(blatt).then_some(Status::Open))
    }

    fn marked(&self, blatt: &BlattId, key: &Key) -> Option<Status> {
        let confirmed = self.base.sheets.get(blatt).and_then(|s| s.marks.get(key));
        let pending = self.overlay.marks.get(blatt).and_then(|m| m.get(key));
        match (confirmed, pending) {
            (Some(c), Some(p)) if c.op >= p.op => Some(c.status),
            (_, Some(p)) => Some(p.status),
            (Some(c), None) => Some(c.status),
            (None, None) => None,
        }
    }

    /// The marks and notes of an opened sheet with the pending edits laid over them; `None` while the sheet is not held.
    pub fn sheet(&self, blatt: &BlattId) -> Option<Sheet> {
        let mut sheet = self.held(blatt)?.into_owned();
        let by = &self.me.principal;
        for mark in self.overlay.marks.get(blatt).into_iter().flat_map(|m| m.values()) {
            sheet.put_mark(
                &mark.key,
                Mark { status: mark.status, op: mark.op.clone(), by: by.clone(), lauf: mark.lauf.clone(), removed: false, darunter: Vec::new() },
            );
        }
        self.lay_notes(blatt, &mut sheet);
        Some(sheet)
    }

    /// The notes of an opened sheet, those of this device that wait among them (without a copy of its many marks); `None` while it is not held.
    pub fn notes(&self, blatt: &BlattId) -> Option<BTreeMap<NoteId, Notiz>> {
        let mut only = Sheet { notes: self.held(blatt)?.notes.clone(), ..Sheet::default() };
        self.lay_notes(blatt, &mut only);
        Some(only.notes)
    }

    /// Lay the pending notes over a sheet.
    fn lay_notes(&self, blatt: &BlattId, sheet: &mut Sheet) {
        let by = &self.me.principal;
        for n in self.overlay.notes.values().filter(|n| &n.blatt == blatt) {
            let (flag, text, pin) = if n.deleted { (None, String::new(), None) } else { (n.flag, n.text.clone(), n.pin.clone()) };
            sheet.put_note(Notiz {
                id: n.id.clone(),
                key: n.key.clone(),
                blatt: n.blatt.clone(),
                flag,
                text,
                rev: n.rev.clone(),
                deleted: n.deleted,
                by: by.clone(),
                pin,
            });
        }
    }

    /// An opened sheet without the pending edits. In a Gebiet just drawn on this device, which the server does not know yet, there is nothing.
    fn held(&self, blatt: &BlattId) -> Option<Cow<'_, Sheet>> {
        let begins = || self.opening.contains_key(blatt) && self.is_new(&blatt.gebiet);
        self.base.sheets.get(blatt).map(Cow::Borrowed).or_else(|| begins().then(Cow::default))
    }

    /// Is the sheet here (opened, and brought by the server or just begun on this device)?
    pub fn holds_sheet(&self, blatt: &BlattId) -> bool {
        self.held(blatt).is_some()
    }

    /// Is there a mark of this device on it that the copy does not hold yet?
    pub fn is_pending(&self, blatt: &BlattId, key: &Key) -> bool {
        self.overlay.marks.get(blatt).is_some_and(|marks| marks.contains_key(key))
    }

    /// Another number once a status in this sheet may have changed: who shows many sheets looks only at those that did.
    pub fn turn(&self, blatt: &BlattId) -> u64 {
        self.turns.of(blatt)
    }

    /// How far a Gebiet is in one task: counted from its sheet when that is held (pending edits included), else as the server last said. `None`: the
    /// server said nothing of it, because it is not for the person to know.
    pub fn known_tally(&self, blatt: &BlattId) -> Option<Tally> {
        let Some(sheet) = self.held(blatt) else { return self.base.tallies.get(blatt).copied() };
        Some(sheet.tally_with(self.overlay.marks.get(blatt).into_iter().flat_map(|m| m.values()).map(|m| (&m.key, &m.op, m.status))))
    }

    /// The same, with nothing done where nothing is known.
    pub fn tally(&self, blatt: &BlattId) -> Tally {
        self.known_tally(blatt).unwrap_or_default()
    }
}
