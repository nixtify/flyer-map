//! The whole system in one process (ARCHITEKTUR.md §2, Leitsatz 4). Devices (`fm_client::Device`), the server of an Aktion with its live channel
//! (`fm_aktion`), and between them a network that loses connections and a storage that fails. Nothing here is a mock of our own code: only the
//! sockets, the clock and the disk are played. Every choice comes from one seed.
use fm_aktion::{log_key, Aktion, Channel, Config, ConnState, Fault, MemJournal, Out};
use fm_client::{Device, Do, Notice, StoredBase, StoredOutbox};
use fm_domain::{BlattId, Body, Caller, Command, Entry, Event, Frame, Geltung, Key, LaufId, Limits, OpId, Reason, Sheet, Status};
use fm_protocol::{ClientMsg, ServerMsg, SheetPage, Snapshot};
use fm_rights::AccessSet;
use fm_testkit::{admin, aktion, command, furniture, org, Rng, NOW};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

mod people;
mod weather;

pub fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

enum Fetch {
    Snapshot,
    Sheet(BlattId),
    HandIn(Vec<fm_domain::Command>),
}

/// The answer to a fetch, on its way to the phone (it can be overtaken by frames of the channel).
enum Arrival {
    Snapshot(Result<Snapshot, Reason>),
    Sheet(BlattId, Result<SheetPage, Reason>),
    HandedIn(Option<Vec<fm_domain::Answer>>),
}

/// One device, the person holding it, and what lies between it and the server.
pub struct Phone {
    pub who: Caller,
    /// The rights the person came with; they change on the way ([`Sim::change_rights`]).
    first: AccessSet,
    pub device: Device,
    name: String,
    /// The phone's clock is off by this much (ms).
    skew: i64,
    conn: Option<u64>,
    up: VecDeque<ClientMsg>,
    down: VecDeque<ServerMsg>,
    fetches: VecDeque<Fetch>,
    arriving: VecDeque<Arrival>,
    /// What is on the phone's disk.
    disk_out: StoredOutbox,
    disk_base: Option<StoredBase>,
    /// The last thing the person set each mark to here (unless they were told it is refused), and the stamp it got.
    pub made: BTreeMap<(BlattId, Key), (OpId, Status)>,
    /// The newest stamp the phone ever gave: its stamps only go up, whatever happens to its clock or to the app.
    newest: Option<OpId>,
    pub notices: Vec<Notice>,
    /// The sheets the person opened, did not close, and could read all the time since.
    pub open: BTreeSet<BlattId>,
}

/// Is this mark still on the phone, for the server to answer?
fn unsent(device: &Device, blatt: &BlattId, key: &Key, op: &OpId) -> bool {
    let out = device.outbox();
    let sent = |c: &Command| matches!(&c.body, Body::Marks { blatt: to, marks } if to == blatt && marks.iter().any(|m| m.op == *op));
    out.inflight.iter().chain(&out.queue).any(sent) || out.marks.get(blatt).is_some_and(|marks| marks.contains_key(key))
}

impl Phone {
    /// Made after the person was told that nobody hears them any more, and kept in case somebody does again.
    pub fn is_unheard(&self, blatt: &BlattId, key: &Key, op: &OpId) -> bool {
        self.device.is_shut() && unsent(&self.device, blatt, key, op)
    }
}

/// A row of the server's log, as far as it is read here.
#[derive(serde::Deserialize)]
struct Beat {
    no: u64,
    entries: Vec<Entry>,
}

pub struct Sim {
    pub rng: Rng,
    pub now: u64,
    pub server: Aktion<MemJournal>,
    channel: Channel,
    config: Config,
    kept: BTreeMap<u64, ConnState>,
    next_conn: u64,
    pub phones: Vec<Phone>,
    /// Faults happen only while this is set.
    pub rough: bool,
    pub stats: BTreeMap<&'static str, u64>,
    /// The Lauf each mark was put in when it took effect at the server.
    counted: BTreeMap<(BlattId, Key), BTreeMap<OpId, Option<LaufId>>>,
    /// The log is read up to this beat.
    beat: u64,
}

const PACE_MS: u32 = 4_000;

impl Sim {
    /// A furnished Aktion and one phone per person.
    pub fn new(seed: u64, people: Vec<Caller>) -> Sim {
        let config = Config { ring: 48, save_every: 6, part_bytes: 600, acks_kept: 12, ..Config::default() };
        let mut server = Aktion::open(MemJournal::default(), frame(), config.clone()).expect("open");
        for (i, body) in furniture().into_iter().enumerate() {
            server.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
        }
        assert!(server.commit().fault.is_none());
        let mut rng = Rng(seed);
        let phones = people
            .into_iter()
            .enumerate()
            .map(|(i, who)| {
                let (name, skew) = (format!("d{i}"), rng.below(240_000) as i64 - 120_000);
                let device = Device::new(frame(), who.clone(), &name, fm_client::Config::default(), None, None, NOW.saturating_add_signed(skew));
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
                    disk_out: StoredOutbox::default(),
                    disk_base: None,
                    made: BTreeMap::new(),
                    newest: None,
                    notices: Vec::new(),
                }
            })
            .collect();
        Sim {
            rng,
            now: NOW,
            server,
            channel: Channel::new(PACE_MS),
            config,
            kept: BTreeMap::new(),
            next_conn: 100,
            phones,
            rough: true,
            stats: BTreeMap::new(),
            counted: BTreeMap::new(),
            beat: 0,
        }
    }

    fn count(&mut self, what: &'static str) {
        *self.stats.entry(what).or_default() += 1;
    }

    fn clock(&self, p: usize) -> u64 {
        self.now.saturating_add_signed(self.phones[p].skew)
    }

    fn route(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Store(id, state) => {
                    self.kept.insert(id, state);
                }
                Out::Send(id, msg) => {
                    if let Some(phone) = self.phones.iter_mut().find(|p| p.conn == Some(id)) {
                        phone.down.push_back(msg);
                    }
                }
                Out::Close(id) => {
                    self.kept.remove(&id);
                    // the frames already on the way still arrive; then the phone sees the channel close
                    if let Some(p) = self.phones.iter().position(|p| p.conn == Some(id)) {
                        self.hang_up(p, false);
                    }
                }
            }
        }
    }

    /// The connection of a phone is gone. `lost`: with everything that was on the way.
    fn hang_up(&mut self, p: usize, lost: bool) {
        let now = self.clock(p);
        let Some(id) = self.phones[p].conn.take() else { return };
        self.channel.disconnect(id);
        self.kept.remove(&id);
        self.phones[p].up.clear();
        if lost {
            self.phones[p].down.clear();
        }
        // what was already sent to it still arrives; then the phone sees the channel close
        while let Some(msg) = self.phones[p].down.pop_front() {
            let dos = self.phones[p].device.frame(msg, now);
            self.perform(p, dos);
        }
        let dos = self.phones[p].device.disconnected(now);
        self.perform(p, dos);
    }

    /// A phone opens its channel anew while the old one is still there: that one is gone, with everything on the way, and nobody tells the device.
    fn replace(&mut self, p: usize) {
        let Some(old) = self.phones[p].conn.take() else { return };
        self.channel.disconnect(old);
        self.kept.remove(&old);
        self.phones[p].up.clear();
        self.phones[p].down.clear();
    }

    fn perform(&mut self, p: usize, dos: Vec<Do>) {
        for what in dos {
            match what {
                Do::Connect => {
                    self.replace(p);
                    if self.rough && self.rng.chance(25) {
                        let now = self.clock(p);
                        let dos = self.phones[p].device.disconnected(now);
                        self.perform(p, dos);
                        continue;
                    }
                    self.next_conn += 1;
                    let id = self.next_conn;
                    self.phones[p].conn = Some(id);
                    let dos = self.phones[p].device.connected();
                    self.perform(p, dos);
                    let outs = self.channel.connect(&self.server, id, self.phones[p].who.clone(), self.now);
                    self.route(outs);
                }
                Do::Send(msg) => {
                    if self.phones[p].conn.is_some() {
                        self.phones[p].up.push_back(msg);
                    }
                }
                Do::HandIn(commands) => self.phones[p].fetches.push_back(Fetch::HandIn(commands)),
                Do::FetchSnapshot => self.phones[p].fetches.push_back(Fetch::Snapshot),
                Do::FetchSheet(g) => self.phones[p].fetches.push_back(Fetch::Sheet(g)),
                Do::SaveOutbox => self.phones[p].disk_out = self.phones[p].device.outbox().clone(),
                Do::SaveBase => {
                    // "soon": sometimes the app dies before
                    if !self.rough || self.rng.chance(60) {
                        self.phones[p].disk_base = Some(self.phones[p].device.base().clone());
                    }
                }
                Do::Tell(notice) => {
                    let phone = &mut self.phones[p];
                    match &notice {
                        Notice::Rejected { body: Body::Marks { blatt, marks }, .. } => {
                            for m in marks {
                                let key = (blatt.clone(), m.key.clone());
                                if phone.made.get(&key).is_some_and(|(op, ..)| *op == m.op) {
                                    phone.made.remove(&key);
                                }
                            }
                        }
                        Notice::Refused { blatt, key, .. } => {
                            phone.made.remove(&(blatt.clone(), key.clone()));
                        }
                        // what nobody hears any more is not lost unseen: the person knows they are out
                        Notice::Shut => {
                            let device = &phone.device;
                            phone.made.retain(|(blatt, key), (op, ..)| !unsent(device, blatt, key, op));
                        }
                        _ => {}
                    }
                    phone.notices.push(notice);
                }
            }
        }
        // a sheet the phone may no longer show is closed, for good
        let now = self.clock(p);
        let phone = &mut self.phones[p];
        phone.open.retain(|g| phone.device.may_in(fm_domain::Action::Read, g, now));
    }

    /// Read in the log in which Lauf the server put each mark: the phone need not know, and once a Lauf is thrown away nothing else tells.
    fn read_log(&mut self) {
        while let Some(beat) = self.beat_after(self.beat) {
            self.beat = beat.no;
            for entry in beat.entries {
                if let Event::MarkSet { blatt, key, op, lauf, .. } = entry.event {
                    let put = self.counted.entry((blatt, key)).or_default().insert(op.clone(), lauf.clone());
                    assert!(put.is_none_or(|before| before == lauf), "the mark {op} was put in one Lauf, and then in another");
                }
            }
        }
    }

    /// Is this mark gone with a Lauf that was thrown away, on purpose? Either the server had put it in that Lauf, or it never took effect because a newer
    /// one of the same Lauf was there already.
    pub fn went_with_its_lauf(&self, sheet: &Sheet, key: &Key, blatt: &BlattId, op: &OpId) -> bool {
        let gone = |lauf: &Option<LaufId>| lauf.as_ref().is_some_and(|lauf| matches!(sheet.geltung.get(lauf), Some(Geltung::Weg { .. })));
        let Some(marks) = self.counted.get(&(blatt.clone(), key.clone())) else { return false };
        marks.get(op).map_or_else(|| marks.range(op..).any(|(_, lauf)| gone(lauf)), gone)
    }

    fn beat_after(&mut self, no: u64) -> Option<Beat> {
        let row = log_key((no + 1) % self.config.ring);
        let beat: Beat = serde_json::from_slice(self.server.journal_mut().blocks.get(&row)?).expect("a beat of the log");
        (beat.no == no + 1).then_some(beat)
    }

    fn commit(&mut self) {
        if self.rough && self.rng.chance(6) {
            self.server.journal_mut().fail_in = Some((1, if self.rng.chance(30) { Fault::Quota } else { Fault::Failed("sim".into()) }));
            self.count("storage faults");
        }
        let outs = self.channel.commit(&mut self.server, self.now);
        if self.server.journal_mut().fail_in.take().is_none() && self.stats.get("storage faults") != self.stats.get("armed") {
            self.count("storage faults felt");
        }
        *self.stats.entry("armed").or_default() = self.stats.get("storage faults").copied().unwrap_or(0);
        self.read_log();
        self.route(outs);
    }

    fn fetch(&mut self, p: usize) {
        let Some(fetch) = self.phones[p].fetches.pop_front() else { return };
        if self.rough && self.rng.chance(20) {
            return self.count("fetches lost");
        }
        // the host stores the open beat before anything is read
        self.commit();
        let who = self.phones[p].who.clone();
        let arrival = match fetch {
            Fetch::Snapshot => Arrival::Snapshot(self.server.snapshot(&who, self.now)),
            Fetch::HandIn(commands) => {
                let heard = self.server.ctx(&who, self.now).may_send(&who, self.server.world());
                Arrival::HandedIn(heard.then(|| {
                    for command in commands {
                        self.server.submit(0, &who, command, self.now);
                    }
                    let (outs, answers) = self.channel.commit_answering(&mut self.server, self.now, Some(0));
                    self.read_log();
                    self.route(outs);
                    self.count("handed in after the end");
                    answers
                }))
            }
            Fetch::Sheet(g) => {
                let page = self.server.sheet(&who, &g, self.now).map(|bytes| bytes.page().expect("a readable page"));
                Arrival::Sheet(g, page)
            }
        };
        self.phones[p].arriving.push_back(arrival);
    }

    /// The answer to a fetch reaches the phone. Frames of the channel may have overtaken it.
    fn arrive(&mut self, p: usize) {
        // answers overtake each other: every fetch is a request of its own
        let at = self.rng.below(self.phones[p].arriving.len().max(1));
        let Some(arrival) = self.phones[p].arriving.remove(at) else { return };
        let now = self.clock(p);
        let device = &mut self.phones[p].device;
        let dos = match arrival {
            Arrival::Snapshot(Ok(snapshot)) => device.got_snapshot(snapshot, now),
            Arrival::Snapshot(Err(reason)) => device.refused(None, &reason, now),
            Arrival::HandedIn(answers) => device.handed_in(answers, now),
            Arrival::Sheet(_, Ok(page)) => device.got_sheet(page, now),
            Arrival::Sheet(g, Err(reason)) => device.refused(Some(&g), &reason, now),
        };
        self.perform(p, dos);
    }

    /// What the server would show this person now: the world, and the sheet of a Gebiet (when it may be read).
    pub fn truth(&mut self, who: &Caller) -> fm_domain::World {
        self.server.snapshot(who, self.now).map(|s| s.world).unwrap_or_default()
    }

    pub fn true_sheet(&mut self, who: &Caller, g: &BlattId) -> Result<Sheet, Reason> {
        let page = self.server.sheet(who, g, self.now)?.page().expect("a readable page");
        let mut sheet = Sheet::default();
        assert!(page.lay_over(&mut sheet));
        Ok(sheet)
    }
}
