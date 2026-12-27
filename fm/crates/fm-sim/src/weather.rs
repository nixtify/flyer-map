//! The weather: what happens next, what breaks, and how everything comes to rest when it clears.
use crate::{frame, phone::Phone, Sim, PACE_MS};
use fm_aktion::{Aktion, Channel};
use fm_client::Device;

impl Sim {
    /// The app is killed and started again: what is on the disk is all it has.
    pub(crate) fn crash(&mut self, p: usize) {
        if self.leads(p) {
            assert_eq!(self.phones[p].disk_out, self.phones[p].to_keep(), "every change of the outbox was said, so it is on the disk");
        }
        self.hang_up(p, true);
        // and the person may have set the phone's clock meanwhile
        if self.rng.chance(40) {
            self.phones[p].skew = self.rng.below(240_000) as i64 - 120_000;
        }
        let now = self.clock(p);
        let starts = self.stats.get("crashes").copied().unwrap_or(0);
        let phone = &mut self.phones[p];
        // (a tab has a name of its own each time it starts: what it did last and nobody knows yet must not be taken for something it does now)
        if phone.tabs.is_some() {
            phone.name = format!("d{p}x{starts}");
        }
        phone.fetches.clear();
        phone.arriving.clear();
        phone.open.clear();
        phone.looked.clear();
        phone.device =
            Device::new(frame(), phone.who.clone(), &phone.name, fm_client::Config::default(), phone.disk_base.clone(), Some(phone.disk_out.clone()), now);
        self.count("crashes");
        self.reopened(p);
    }

    /// The server sleeps and wakes: memory is gone, the storage and the sockets are not. A beat that was open is lost.
    pub(crate) fn sleep(&mut self) {
        let journal = std::mem::take(self.server.journal_mut());
        self.server = Aktion::open(journal, frame(), self.config.clone()).expect("wake");
        self.channel = Channel::restore(&self.server, PACE_MS, self.kept.iter().map(|(id, s)| (*id, s.clone())).collect(), self.now);
        self.phones.iter_mut().for_each(Phone::server_sleeps);
        self.count("sleeps");
    }

    /// A phone for which `ready` holds, if there is one.
    pub(crate) fn any(&mut self, ready: impl Fn(&Phone) -> bool) -> Option<usize> {
        let able: Vec<usize> = (0..self.phones.len()).filter(|p| !self.phones[*p].frozen() && ready(&self.phones[*p])).collect();
        let p = (!able.is_empty()).then(|| *self.rng.pick(&able))?;
        self.look_who_leads(p);
        Some(p)
    }

    /// One thing happens. Most of the time the system works; now and then something breaks.
    pub fn step(&mut self) {
        self.now += 1 + self.rng.below(700) as u64;
        let p = self.rng.below(self.phones.len());
        self.phones[p].look();
        if self.phones[p].tabs.is_some() && self.tab_step(p) {
            return;
        }
        match self.rng.below(1000) {
            0..=199 => self.act(p),
            200..=349 => self.tick(p),
            350..=519 => {
                if let Some(p) = self.any(|phone| phone.conn.is_some() && !phone.up.is_empty()) {
                    self.deliver_up(p);
                }
            }
            520..=619 => self.commit(),
            620..=829 => {
                if let Some(p) = self.any(|phone| !phone.down.is_empty()) {
                    self.deliver_down(p);
                }
            }
            830..=899 => {
                if let Some(p) = self.any(|phone| !phone.fetches.is_empty()) {
                    self.fetch(p);
                }
            }
            900..=969 => {
                if let Some(p) = self.any(|phone| !phone.arriving.is_empty()) {
                    self.arrive(p);
                }
            }
            _ if !self.rough => {}
            970..=984 => {
                self.hang_up(p, true);
                self.count("connections lost");
            }
            985..=990 => self.crash(p),
            991..=994 => self.sleep(),
            995..=997 => self.change_rights(p),
            _ => {
                self.server.rest().ok();
            }
        }
    }

    /// The weather clears: no more faults, and everything is carried out until nothing is on the way and nobody waits for an answer.
    pub fn settle(&mut self) {
        self.rough = false;
        let mut still = 0;
        for round in 0..20_000 {
            self.now += 250;
            for p in 0..self.phones.len() {
                self.settle_tabs(p);
                self.tick(p);
                while self.deliver_up(p) {}
                self.fetch(p);
                self.arrive(p);
            }
            self.commit();
            for p in 0..self.phones.len() {
                self.look_who_leads(p);
                while self.deliver_down(p) {}
            }
            let quiet = |p: &Phone| {
                let idle = p.fetches.is_empty() && p.arriving.is_empty() && p.nothing_between_tabs();
                (p.device.is_shut() && idle)
                    || p.device.waiting() == 0
                        && p.device.outbox().settling.is_empty()
                        && idle
                        && p.device.asking() == 0
                        && p.up.is_empty()
                        && p.down.is_empty()
                        && p.device.cursor() == self.server.head()
            };
            // (what a phone only asks for with its next tick shows in the round after)
            still = if self.phones.iter().all(quiet) { still + 1 } else { 0 };
            if round > 5 && still >= 2 {
                return;
            }
        }
        let stuck: Vec<String> = (0..self.phones.len()).map(|p| self.describe(p)).collect();
        panic!("the system does not come to rest (head {}, floor {}):\n{}", self.server.head(), self.server.floor(), stuck.join("\n"));
    }
}
