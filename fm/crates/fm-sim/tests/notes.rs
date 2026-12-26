//! Who reads the notes of a Gebiet when helpers come and go. The big storms rarely hit the moment that counts, so this one is narrow: one phone, one
//! Gebiet, twelve notes, and between them everything that can come too late: beats that are lost, crashes, sheets and snapshots still on the way.
//! The wires are its own and not those of `Sim`: there every answer has a delay, here the dice say which one comes next, and that is what hits it.
use fm_aktion::{Aktion, Channel, Config as ServerConfig, Fault, MemJournal, Out, Read};
use fm_client::{Config, Device, Do, StoredBase, StoredOutbox};
use fm_domain::{BlattId, Body, Caller, Frame, Limits, NoteId, NoteIn, Reason, Sheet};
use fm_protocol::{ClientFrame, ClientMsg, ServerMsg, SheetPage, Snapshot};
use fm_rights::Capability;
use fm_testkit::*;
use std::collections::VecDeque;

const BEAT_MS: u32 = 4_000;

/// An answer to a fetch, as the server gave it, still on its way.
enum Answer {
    Sheet(BlattId, Result<SheetPage, Reason>),
    Snapshot(Result<Snapshot, Reason>),
}

struct Narrow {
    server: Aktion<MemJournal>,
    channel: Channel,
    device: Device,
    who: Caller,
    /// The connection now, and how many there were.
    conn: Option<u64>,
    conns: u64,
    now: u64,
    down: VecDeque<ServerMsg>,
    up: VecDeque<ClientMsg>,
    /// Fetches the server has not seen yet; `None` asks for the snapshot.
    asked: VecDeque<Option<BlattId>>,
    answers: Vec<Answer>,
    disk: (StoredOutbox, Option<StoredBase>),
    rng: Rng,
    commands: u64,
    laeufe: u64,
    /// The person has the Gebiet open, so the phone must hold its sheet in the end.
    open: bool,
}

fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

impl Narrow {
    /// The phone is connected and has the Gebiet open.
    fn new(seed: u64, who: Caller) -> Narrow {
        // every fourth server forgets so fast that catching up takes a snapshot
        let ring = if seed.is_multiple_of(4) { 4 } else { 64 };
        let config = ServerConfig { ring, save_every: 5, part_bytes: 600, ..ServerConfig::default() };
        let mut server = Aktion::open(MemJournal::default(), frame(), config).unwrap();
        for (i, body) in furniture().into_iter().enumerate() {
            server.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
        }
        server.commit();
        let mut sim = Narrow {
            server,
            channel: Channel::new(BEAT_MS),
            device: Device::new(frame(), who.clone(), "dev", Config::default(), None, None, NOW),
            who,
            conn: None,
            conns: 0,
            now: NOW,
            down: VecDeque::new(),
            up: VecDeque::new(),
            asked: VecDeque::new(),
            answers: Vec::new(),
            disk: Default::default(),
            rng: Rng(seed * 104_729 + 1),
            commands: 0,
            laeufe: 0,
            open: true,
        };
        sim.calm(30);
        let todo = sim.device.open(&blatt("h1"), sim.now);
        sim.run(todo);
        sim.calm(10);
        assert!(sim.device.is_live(), "seed {seed}: it starts connected");
        sim
    }

    fn run(&mut self, todo: Vec<Do>) {
        for what in todo {
            match what {
                Do::Connect => {
                    self.cut();
                    self.conns += 1;
                    self.conn = Some(self.conns);
                    let todo = self.device.connected();
                    self.run(todo);
                    let outs = self.channel.connect(&self.server, self.conns, self.who.clone(), self.now);
                    self.route(outs);
                }
                Do::Send(message) if self.conn.is_some() => self.up.push_back(message),
                Do::FetchSnapshot => self.asked.push_back(None),
                Do::FetchSheet(id) => self.asked.push_back(Some(id)),
                Do::SaveOutbox => {
                    let copy = self.disk.1.as_ref().map_or(0, |base| base.cursor);
                    self.disk.0 = self.device.outbox().keeping(&self.disk.0.settling, copy);
                }
                // the base is saved now and then only, so what a crash leaves may be old
                Do::SaveBase if self.rng.chance(70) => self.disk.1 = Some(self.device.base().clone()),
                _ => {}
            }
        }
    }

    fn cut(&mut self) {
        if let Some(old) = self.conn.take() {
            self.channel.disconnect(old);
        }
        self.up.clear();
        self.down.clear();
    }

    fn route(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Send(id, message) if Some(id) == self.conn => self.down.push_back(message),
                _ => {}
            }
        }
    }

    /// The beat; `lost`: it could not be stored.
    fn beat(&mut self, lost: bool) {
        self.server.journal_mut().fail_in = lost.then(|| (1, Fault::Failed("lost for the test".into())));
        let outs = self.channel.commit(&mut self.server, self.now);
        self.server.journal_mut().fail_in = None;
        self.route(outs);
    }

    /// The server answers the oldest fetch, as `fm-edge` does.
    fn serve(&mut self, lost: bool) {
        let Some(asked) = self.asked.pop_front() else { return };
        if self.server.store_first(if asked.is_some() { Read::Stored } else { Read::World }) {
            self.beat(lost);
        }
        self.answers.push(match asked {
            Some(id) => {
                let page = self.server.sheet(&self.who, &id, self.now).map(|sheet| sheet.page().unwrap());
                Answer::Sheet(id, page)
            }
            None => Answer::Snapshot(self.server.snapshot(&self.who, self.now)),
        });
    }

    fn arrives(&mut self, answer: usize) {
        let todo = match self.answers.remove(answer) {
            Answer::Sheet(_, Ok(page)) => self.device.got_sheet(page, self.now),
            Answer::Sheet(id, Err(reason)) => self.device.refused(Some(&id), &reason, self.now),
            Answer::Snapshot(Ok(snapshot)) => self.device.got_snapshot(snapshot, self.now),
            Answer::Snapshot(Err(reason)) => self.device.refused(None, &reason, self.now),
        };
        self.run(todo);
    }

    fn one_down(&mut self) {
        if let Some(message) = self.down.pop_front() {
            let todo = self.device.frame(message, self.now);
            self.run(todo);
        }
    }

    fn one_up(&mut self) {
        if let (Some(id), Some(message)) = (self.conn, self.up.pop_front()) {
            let outs = self.channel.frame(&mut self.server, id, ClientFrame::new(message), self.now);
            self.route(outs);
        }
    }

    fn wait(&mut self, ms: u64) {
        self.now += ms;
        let todo = self.device.tick(self.now);
        self.run(todo);
    }

    fn talk(&mut self) {
        while !self.up.is_empty() {
            self.one_up();
        }
        while !self.down.is_empty() {
            self.one_down();
        }
    }

    /// So many beats in which nothing goes wrong.
    fn calm(&mut self, beats: usize) {
        for _ in 0..beats {
            self.wait(BEAT_MS.into());
            self.talk();
            self.beat(false);
            self.talk();
            while !self.asked.is_empty() {
                self.serve(false);
            }
            while !self.answers.is_empty() {
                self.arrives(0);
            }
            self.talk();
        }
    }

    /// A command of somebody, from another device.
    fn elsewhere(&mut self, who: &Caller, body: Body) {
        self.commands += 1;
        self.server.submit(0, who, command(&format!("o{}", self.commands), body), self.now);
    }

    fn here(&mut self, body: Body) {
        let todo = self.device.act(body, self.now).1;
        self.run(todo);
    }

    fn note(&mut self) {
        let deleted = self.rng.chance(15);
        let (house_no, id) = (self.rng.below(4), format!("n{}", self.rng.below(12)));
        self.now += 1;
        let text = if deleted { String::new() } else { format!("t{}", self.commands) };
        let rev = stamp(self.now, "admin");
        let note = NoteIn { id: NoteId::new(id), key: house(house_no), blatt: blatt("h1"), flag: None, text, rev, deleted, pin: None };
        self.elsewhere(&admin(), Body::Note { note });
    }

    /// One thing happens, any thing.
    fn step(&mut self) {
        let (me, other) = (self.who.clone(), helper("heidi"));
        self.laeufe += 1;
        let lauf = format!("s{}", self.laeufe);
        match self.rng.below(100) {
            0..=9 => self.elsewhere(&me, collect(&lauf, "h1")),
            10..=19 => self.elsewhere(&me, release("h1")),
            20..=23 => self.elsewhere(&other, collect(&lauf, "h1")),
            24..=26 => self.elsewhere(&other, release("h1")),
            27..=41 => self.note(),
            42..=44 => self.here(collect(&lauf, "h1")),
            45..=47 => self.here(release("h1")),
            48..=61 => {
                let lost = self.rng.chance(20);
                self.beat(lost);
            }
            62..=75 => self.one_down(),
            76..=80 => self.one_up(),
            81..=86 => {
                let lost = self.rng.chance(20);
                self.serve(lost);
            }
            // in any order: a later answer may overtake
            87..=90 if !self.answers.is_empty() => {
                let which = self.rng.below(self.answers.len());
                self.arrives(which);
            }
            91..=95 => {
                let ms = self.rng.below(5_000) as u64;
                self.wait(ms);
            }
            96 if self.conn.is_some() => {
                self.cut();
                let todo = self.device.disconnected(self.now);
                self.run(todo);
            }
            // the app dies and starts again from what it had saved
            97 => {
                self.cut();
                self.asked.clear();
                self.answers.clear();
                // what was open is remembered with the base
                self.device = Device::new(frame(), self.who.clone(), "dev", Config::default(), self.disk.1.clone(), Some(self.disk.0.clone()), self.now);
                self.open = self.device.opened().contains(&blatt("h1"));
            }
            98 => {
                self.open = false;
                let todo = self.device.close(&blatt("h1"));
                self.run(todo);
            }
            99 => {
                self.open = true;
                let todo = self.device.open(&blatt("h1"), self.now);
                self.run(todo);
            }
            _ => {}
        }
    }

    /// Once it is calm the phone shows the notes the server would give this person now: none too many, none missing. Whether they may read them;
    /// `None` when the person closed the Gebiet.
    fn prove(&mut self, seed: u64) -> Option<bool> {
        self.calm(25);
        assert!(self.device.is_live(), "seed {seed}: connected again");
        if !self.open {
            return None;
        }
        let shown = self.device.sheet(&blatt("h1")).unwrap_or_else(|| panic!("seed {seed}: the Gebiet is open and the phone does not hold it"));
        let page = self.server.sheet(&self.who, &blatt("h1"), self.now).unwrap().page().unwrap();
        let reads = page.notes;
        let mut right = Sheet::default();
        page.lay_over(&mut right);
        assert_eq!(shown.notes, right.notes, "seed {seed}: the notes of who may{} read them", if reads { "" } else { " not" });
        Some(reads)
    }
}

/// Mostly a Helper; every fifth time somebody who only looks on but may collect.
fn somebody(seed: u64) -> Caller {
    if !seed.is_multiple_of(5) {
        return helper("hugo");
    }
    let mut who = viewer();
    who.principal = "vicoll".into();
    who.access.grants[0].plus.push(Capability::Collect);
    who
}

/// How often the notes could be read at the end, and how often not.
fn storms(seeds: impl Iterator<Item = u64>) -> (u32, u32) {
    let (mut readable, mut hidden) = (0, 0);
    for seed in seeds {
        let mut sim = Narrow::new(seed, somebody(seed));
        for _ in 0..15 + sim.rng.below(80) {
            sim.step();
        }
        match sim.prove(seed) {
            Some(true) => readable += 1,
            Some(false) => hidden += 1,
            None => {}
        }
    }
    (readable, hidden)
}

#[test]
fn a_phone_shows_the_notes_its_person_may_read_and_no_others() {
    // It is rare: without coming and leaving as a change of rights (`comes_or_leaves` in `fm_domain::handle`) seed 1090 fails, and one more of these.
    // Whoever changes a step moves that: take the rule out once to see that some seed here still fails.
    let (readable, hidden) = storms(1_000..2_000);
    assert!(readable > 200 && hidden > 200, "both happened often: {readable} times to be read, {hidden} times not");
}

#[test]
#[ignore = "long: run by hand after a change to the sync"]
fn the_same_over_many_more_storms() {
    std::thread::scope(|threads| {
        for part in 0..4 {
            threads.spawn(move || storms((2_000 + part..30_000).step_by(4)));
        }
    });
}
