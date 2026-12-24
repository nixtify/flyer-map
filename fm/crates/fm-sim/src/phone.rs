//! One device in the simulation, and what lies between it and the server.
use fm_client::{Device, Do, Notice, StoredBase, StoredOutbox};
use fm_domain::{BlattId, Body, Caller, Frame, Key, OpId, Reason, Status};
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
    /// What is on the phone's disk.
    pub(crate) disk_out: StoredOutbox,
    pub(crate) disk_base: Option<StoredBase>,
    /// The last thing the person set each mark to here (unless they were told it is refused), and the stamp it got. What the server must hold in the
    /// end, or the phone still, if its person is out ([`Sim::prove`]).
    pub made: BTreeMap<(BlattId, Key), (OpId, Status)>,
    /// The newest stamp the phone ever gave: its stamps only go up, whatever happens to its clock or to the app.
    pub(crate) newest: Option<OpId>,
    pub notices: Vec<Notice>,
    /// The marks that were refused on their own, with their stamps.
    pub refused: Vec<(BlattId, OpId, Reason)>,
    /// The sheets the person opened, did not close, and could read all the time since.
    pub open: BTreeSet<BlattId>,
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
            disk_out: StoredOutbox::default(),
            disk_base: None,
            made: BTreeMap::new(),
            newest: None,
            notices: Vec::new(),
            refused: Vec::new(),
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

    /// Is this very edit still on the phone, not answered?
    pub(crate) fn still_waits(&self, g: &BlattId, key: &Key, op: &OpId) -> bool {
        let out = self.device.outbox();
        let sent = out.inflight.iter().chain(&out.queue).filter_map(|c| match &c.body {
            Body::Marks { blatt, marks } if blatt == g => Some(marks),
            _ => None,
        });
        let gathered = out.marks.get(g).and_then(|marks| marks.get(key));
        sent.flatten().chain(gathered).any(|m| m.key == *key && m.op == *op)
    }

    /// One mark was refused on its own, and the person was told: it need not stand. (Unless they have set it again since.)
    pub(crate) fn told_of(&mut self, g: &BlattId, key: &Key, reason: &Reason) {
        let at = (g.clone(), key.clone());
        let Some((op, _)) = self.made.get(&at).filter(|(op, _)| !self.still_waits(g, key, op)) else { return };
        self.refused.push((g.clone(), op.clone(), reason.clone()));
        self.made.remove(&at);
    }
}
