//! The whole system in one process (ARCHITEKTUR.md §2, Leitsatz 4). Devices (`fm_client::Device`), the server of an Aktion with its live channel
//! (`fm_aktion`), and between them a network that loses connections and a storage that fails. Nothing here is a mock of our own code: only the
//! sockets, the clock and the disk are played. Every choice comes from one seed.
use fm_aktion::{Aktion, Channel, Config, ConnState, MemJournal};
use fm_domain::{BlattId, Body, Caller, Frame, Key, LaufId, Limits, OpId, Reason, Sheet};
use fm_testkit::{admin, aktion, command, furniture, org, Rng, NOW};
use std::collections::BTreeMap;

pub mod einsatz;
mod log;
mod people;
mod phone;
mod proof;
mod tabs;
mod weather;
mod wires;

pub use phone::Phone;

pub fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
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
        // small on purpose: the ring turns often, and the state is saved and cut into parts all the time
        Sim::furnished(seed, people, furniture(), Config { ring: 48, save_every: 6, part_bytes: 600, ..Config::default() })
    }

    /// An Aktion with these things in it (sent by the admin) and one phone per person.
    pub fn furnished(seed: u64, people: Vec<Caller>, things: Vec<Body>, config: Config) -> Sim {
        let mut server = Aktion::open(MemJournal::default(), frame(), config.clone()).expect("open");
        for (i, body) in things.into_iter().enumerate() {
            server.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
        }
        let done = server.commit();
        let refused = done.answers.iter().find(|(_, a)| !a.verdict.is_accepted());
        assert!(done.fault.is_none() && refused.is_none(), "the Aktion could not be furnished: {refused:?}");
        let mut rng = Rng(seed);
        let phones = people
            .into_iter()
            .enumerate()
            .map(|(i, who)| {
                let skew = rng.below(240_000) as i64 - 120_000;
                Phone::new(frame(), who, format!("d{i}"), skew, NOW)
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

    pub(crate) fn count(&mut self, what: &'static str) {
        *self.stats.entry(what).or_default() += 1;
    }

    pub(crate) fn clock(&self, p: usize) -> u64 {
        self.now.saturating_add_signed(self.phones[p].skew)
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
