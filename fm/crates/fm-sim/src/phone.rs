//! One device in the simulation, and what lies between it and the server.
use crate::tabs::Tab;
use fm_client::{Device, Do, Notice, StoredBase, StoredOutbox, Untold};
use fm_domain::{Answer, BlattId, Body, Caller, CommandId, Frame, Key, OpId, Reason, Status, Verdict};
use fm_protocol::{ClientMsg, ServerMsg, SheetPage, Snapshot};
use fm_rights::AccessSet;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(crate) enum Fetch {
    Snapshot,
    Sheet(BlattId),
    HandIn(Vec<fm_domain::Command>),
}

/// The answer to a fetch, on its way to the phone (it can be overtaken by frames of the channel).
pub(crate) enum Arrival {
    Snapshot(Result<Snapshot, Reason>),
    Sheet(BlattId, Result<SheetPage, Reason>),
    HandedIn(Option<Vec<fm_domain::Answer>>),
}

/// One device, the person holding it, and what lies between it and the server.
pub struct Phone {
    pub who: Caller,
    /// The rights the person came with; they change on the way ([`Sim::change_rights`]).
    pub(crate) first: AccessSet,
    pub device: Device,
    pub(crate) name: String,
    /// The phone's clock is off by this much (ms).
    pub(crate) skew: i64,
    pub(crate) conn: Option<u64>,
    pub(crate) up: VecDeque<ClientMsg>,
    pub(crate) down: VecDeque<ServerMsg>,
    pub(crate) fetches: VecDeque<Fetch>,
    pub(crate) arriving: VecDeque<Arrival>,
    /// Without a network: nothing is sent, nothing arrives, no channel opens. The person works on.
    pub(crate) offline: bool,
    /// This is another tab of the browser on that phone: they share its disk ([`Sim::share`]).
    pub(crate) tabs: Option<Tab>,
    /// What is on the phone's disk.
    pub(crate) disk_out: StoredOutbox,
    pub(crate) disk_base: Option<StoredBase>,
    /// Notes of tabs that do not lead, for the one that does (on the disk of both).
    pub(crate) disk_notes: BTreeMap<(String, u64), Untold>,
    /// The last thing the person set each mark to here (unless they were told it is refused), and the stamp it got. What the server must hold in the
    /// end, or the phone still, if its person is out ([`Sim::prove`]).
    pub made: BTreeMap<(BlattId, Key), (OpId, Status)>,
    /// The newest stamp the phone ever gave: its stamps only go up, whatever happens to its clock or to the app.
    pub(crate) newest: Option<OpId>,
    pub notices: Vec<Notice>,
    /// The commands the phone heard a "no" to; those the server said it did, whether or not that arrived; and those it may judge a second time.
    heard_no: BTreeSet<CommandId>,
    done: BTreeSet<CommandId>,
    asked_anew: BTreeSet<CommandId>,
    /// The marks that were refused on their own, with their stamps.
    pub refused: Vec<(BlattId, OpId, Reason)>,
    /// What a map on this phone saw last: per sheet its turn, and every status that is not open.
    pub(crate) looked: BTreeMap<BlattId, (u64, BTreeMap<Key, Status>)>,
    /// The sheets the person opened, did not close, and could read all the time since.
    pub open: BTreeSet<BlattId>,
}

/// Is this a "no"? (What could not be stored is sent again, and nobody is told.)
fn is_no(verdict: &Verdict) -> bool {
    matches!(verdict, Verdict::Rejected { reason } if !matches!(reason, Reason::Storage | Reason::Quota))
}

impl Phone {
    /// A phone on which the app was never opened before.
    pub(crate) fn new(frame: Frame, who: Caller, name: String, skew: i64, now: u64) -> Phone {
        let device = Device::new(frame, who.clone(), &name, fm_client::Config::default(), None, None, now.saturating_add_signed(skew));
        Phone {
            first: who.access.clone(),
            who,
            open: BTreeSet::new(),
            device,
            name,
            skew,
            conn: None,
            up: VecDeque::new(),
            down: VecDeque::new(),
            fetches: VecDeque::new(),
            arriving: VecDeque::new(),
            offline: false,
            tabs: None,
            disk_out: StoredOutbox::default(),
            disk_base: None,
            disk_notes: BTreeMap::new(),
            made: BTreeMap::new(),
            newest: None,
            notices: Vec::new(),
            heard_no: BTreeSet::new(),
            done: BTreeSet::new(),
            asked_anew: BTreeSet::new(),
            refused: Vec::new(),
            looked: BTreeMap::new(),
        }
    }

    /// A map that shows what the device holds looks again only at the sheets whose turn moved: where it did not move, every status is still the one
    /// it saw last.
    pub(crate) fn look(&mut self) {
        let mut keys: BTreeMap<BlattId, BTreeSet<Key>> = BTreeMap::new();
        for (blatt, key) in self.made.keys() {
            keys.entry(blatt.clone()).or_default().insert(key.clone());
        }
        for (blatt, (_, last)) in &self.looked {
            keys.entry(blatt.clone()).or_default().extend(last.keys().cloned());
        }
        for (blatt, sheet) in &self.device.base().sheets {
            keys.entry(blatt.clone()).or_default().extend(sheet.marks.keys().cloned());
        }
        for (blatt, keys) in keys {
            let turn = self.device.turn(&blatt);
            let now: BTreeMap<Key, Status> =
                keys.into_iter().map(|key| (key.clone(), self.device.status(&blatt, &key))).filter(|(_, status)| *status != Status::Open).collect();
            if let Some((_, last)) = self.looked.get(&blatt).filter(|(before, _)| *before == turn) {
                assert_eq!(*last, now, "{}: a status in {blatt} changed and nobody was told", self.name);
            }
            self.looked.insert(blatt, (turn, now));
        }
    }

    /// The person sets houses to a status, and remembers it. Nothing, if the app does not let them.
    pub(crate) fn mark(&mut self, blatt: &BlattId, keys: &[Key], status: Status, now: u64) -> Vec<Do> {
        let Ok(dos) = self.device.mark(blatt, keys, status, now) else { return Vec::new() };
        let before = self.newest.clone();
        for key in keys {
            let stamp = self.device.outbox().marks[blatt][key].op.clone();
            assert!(before.as_ref().is_none_or(|before| *before < stamp), "{}: a stamp that is not later than the one before", self.name);
            self.newest = self.newest.take().max(Some(stamp.clone()));
            self.made.insert((blatt.clone(), key.clone()), (stamp, status));
        }
        dos
    }

    /// The server answers. What it did (more than find it done already) stays done, and what the person was told no to it does not do after all.
    pub(crate) fn says(&mut self, answers: &[Answer]) {
        for Answer { cid, verdict } in answers {
            if matches!(verdict, Verdict::Accepted { applied: 1.., .. }) {
                assert!(!self.heard_no.contains(cid) || self.asked_anew.contains(cid), "{}: told no to {cid}, and yet it is done", self.name);
                self.done.insert(cid.clone());
            } else {
                assert!(!is_no(verdict) || !self.done.contains(cid), "{}: {cid} is done, and yet the answer is {verdict:?}", self.name);
            }
        }
    }

    /// The answers reach the phone. (A tab that leads no more takes no notice of them and tells the person nothing: whoever leads now asks again.)
    pub(crate) fn hears(&mut self, answers: &[Answer]) {
        if !self.device.leads() {
            return;
        }
        self.heard_no.extend(answers.iter().filter(|a| is_no(&a.verdict)).map(|a| a.cid.clone()));
    }

    /// The server sleeps, and with that forgets what it refused. (Really it does so after a while in which nothing arrived, so nothing it answered is
    /// still under way; here it does at any moment.) What is not answered by now may be judged anew.
    pub(crate) fn server_sleeps(&mut self) {
        let sent = self.up.iter().filter_map(|msg| match msg {
            ClientMsg::Commands { commands } => Some(commands),
            _ => None,
        });
        let handed_in = self.fetches.iter().filter_map(|fetch| if let Fetch::HandIn(commands) = fetch { Some(commands) } else { None });
        self.asked_anew.extend(self.device.outbox().inflight.iter().chain(sent.chain(handed_in).flatten()).map(|c| c.cid.clone()));
    }

    /// As the app does it: what is answered leaves the stored outbox only once the stored copy holds it.
    pub(crate) fn to_keep(&self) -> StoredOutbox {
        self.device.outbox().keeping(&self.disk_out.settling, self.disk_base.as_ref().map_or(0, |base| base.cursor))
    }

    /// Is this very edit still on the phone, not answered? (Of another tab the device may not have heard yet.)
    pub(crate) fn still_waits(&self, g: &BlattId, key: &Key, op: &OpId) -> bool {
        std::iter::once(self.device.outbox()).chain(self.disk_notes.values().map(Untold::edits)).any(|out| waits_in(out, g, key, op))
    }
}

fn waits_in(out: &StoredOutbox, g: &BlattId, key: &Key, op: &OpId) -> bool {
    let sent = out.inflight.iter().chain(&out.queue).filter_map(|c| match &c.body {
        Body::Marks { blatt, marks } if blatt == g => Some(marks),
        _ => None,
    });
    let gathered = out.marks.get(g).and_then(|marks| marks.get(key));
    sent.flatten().chain(gathered).any(|m| m.key == *key && m.op == *op)
}
