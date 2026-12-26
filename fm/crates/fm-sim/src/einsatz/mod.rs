//! A day out with fifty phones (Entwicklungsplan, Etappe 2). Where [`Sim::step`] lets anything happen in any order, this is a course of things that do
//! happen, by the clock: everybody works and sends on the beat of the server, a third of the phones is without a network for minutes and works on,
//! people lose rights and get them back meanwhile, Läufe end while their guests are in a cellar, and some hand in hours later.
//!
//! What it is for: with so many at once everything is stored in as few rows as planned ([`Rows`]), and nobody is refused anything who only did
//! their work ([`Einsatz::wrongly_refused`]). That every phone ends with the same state and nothing is lost is [`Sim::prove`].
mod handgriffe;
pub mod leute;

use crate::{Sim, PACE_MS};
use fm_aktion::Config;
use fm_client::Notice;
use fm_domain::{BlattId, Body, GebietIn, OpId, Reason};
use fm_rights::{Capability, Grant, Role};
use fm_testkit::{gebiet, gruppe};
use leute::*;
use std::collections::BTreeSet;

const QUARTER_MS: u64 = 250;
const MINUTE: u64 = 60_000;

/// The rows the day has cost so far, as the free plan of the host counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    /// Beats in which something was stored.
    pub active: u64,
    /// Rows of the log.
    pub log: u64,
    /// Rows that saved the state (the world, and the parts of the sheets that changed).
    pub saved: u64,
}

pub struct Einsatz {
    pub sim: Sim,
    began: u64,
    active: BTreeSet<u64>,
    /// Writes and rows from before the day began.
    before: (u64, u64),
    seen_writes: u64,
}

impl Einsatz {
    pub fn new(seed: u64) -> Einsatz {
        let mut sim = Sim::furnished(seed, people(), things(), Config::default());
        for p in 0..sim.phones.len() {
            if let Some(lauf) = out_with(p) {
                let now = sim.clock(p);
                let dos = sim.phones[p].device.join(Some(lauf), now);
                sim.perform(p, dos);
            }
        }
        sim.server.rest().expect("nothing fails yet");
        let journal = sim.server.journal_mut();
        let before = (journal.writes, journal.rows_written);
        Einsatz { began: sim.now, sim, active: BTreeSet::new(), before, seen_writes: before.0 }
    }

    /// The whole day, until everybody is home and has a network.
    pub fn run(seed: u64) -> Einsatz {
        let mut day = Einsatz::new(seed);
        for minute in 0..24 {
            day.happens(minute);
            day.work(MINUTE, true);
        }
        // the evening: nobody works any more, and those without a network come home one after the other
        day.sim.rough = false;
        for (hours_later, p) in [(1, guest_no(3)), (1, member_of(7, 1)), (3, guest_no(4))] {
            let home = day.began + hours_later * 60 * MINUTE;
            day.sim.now = day.sim.now.max(home);
            day.network(p, true);
            day.work(MINUTE, false);
        }
        day.sim.settle();
        day
    }

    /// What the day has in store, by the minute.
    fn happens(&mut self, minute: u64) {
        let in_the_tunnel = |third: usize| (0..admin_no(0)).filter(move |p| p % 3 == third);
        match minute {
            3 => in_the_tunnel(1).for_each(|p| self.network(p, false)),
            // rights change while the phone of the person is away, and while it is there
            5 => {
                self.rights(member_of(3, 2), |grant| grant.minus.push(Capability::Mark));
                self.sim.phones[member_of(4, 1)].who.access.grants.clear();
                self.sim.kick(member_of(4, 1));
                self.rights(helper_no(3), |grant| *grant = Grant::new(Role::Viewer, grant.scope.clone()));
            }
            // the first Lauf ends: one guest is in the tunnel and hands in later, the others are out at once
            7 => self.sim.command(lead_of(1), Body::RunEnd { id: lauf(1), at: None }),
            8 => {
                self.sim.sleep();
                self.hand_over();
            }
            // (somebody may have renamed it at the same moment: then once more)
            10 | 11 => self.hand_over(),
            9 => in_the_tunnel(1).for_each(|p| self.network(p, true)),
            // let in again, with everything they did in the tunnel still on the phone
            12 => {
                for p in [member_of(4, 1), member_of(3, 2), helper_no(3)] {
                    self.sim.phones[p].who.access = self.sim.phones[p].first.clone();
                    self.sim.kick(p);
                    self.sim.crash(p);
                }
            }
            13 => in_the_tunnel(2).for_each(|p| self.network(p, false)),
            16 => in_the_tunnel(2).for_each(|p| self.network(p, true)),
            17 => [guest_no(3), guest_no(4), member_of(7, 1)].into_iter().for_each(|p| self.network(p, false)),
            20 => self.sim.command(lead_of(2), Body::RunEnd { id: lauf(2), at: None }),
            _ => {}
        }
    }

    /// The admin gives a Gebiet of the fifth Gruppe to the sixth.
    fn hand_over(&mut self) {
        let g = GebietIn::of(self.sim.server.world().gebiet(&gebiet("g5b")).expect("it is there"));
        if g.gruppe == Some(gruppe("g5")) {
            self.sim.command(admin_no(0), Body::Gebiet { gebiet: GebietIn { gruppe: Some(gruppe("g6")), ..g } });
        }
    }

    fn network(&mut self, p: usize, there: bool) {
        self.sim.phones[p].offline = !there;
        if !there {
            self.sim.hang_up(p, true);
            self.sim.phones[p].arriving.clear();
        }
    }

    fn rights(&mut self, p: usize, change: impl Fn(&mut Grant)) {
        change(&mut self.sim.phones[p].who.access.grants[0]);
        self.sim.kick(p);
    }

    /// Time passes, a quarter of a second at a time: every app ticks once a second, everybody does something every ten seconds or so, frames take
    /// up to a second, and the server stores a beat when its clock passes a multiple of the pace.
    fn work(&mut self, ms: u64, busy: bool) {
        for _ in 0..ms / QUARTER_MS {
            let sim = &mut self.sim;
            sim.now += QUARTER_MS;
            for p in 0..sim.phones.len() {
                if (sim.now / QUARTER_MS + p as u64).is_multiple_of(4) {
                    if busy && sim.rng.chance(10) {
                        sim.handgriff(p);
                    }
                    sim.tick(p);
                }
                if busy && sim.rng.below(4 * 60 * 10) == 0 {
                    sim.hang_up(p, true);
                    sim.count("connections lost");
                }
                if busy && sim.rng.below(4 * 60 * 40) == 0 {
                    sim.crash(p);
                }
                if sim.rng.chance(50) {
                    sim.deliver_up(p);
                    sim.fetch(p);
                }
                if sim.rng.chance(50) {
                    sim.deliver_down(p);
                    sim.arrive(p);
                }
            }
            if sim.now.is_multiple_of(u64::from(PACE_MS)) {
                sim.commit();
                sim.sweep();
            }
            self.look_at_the_rows();
        }
    }

    /// Which beat a new row of the log belongs to: the one that ends with this quarter of a second, or that it lies in.
    fn look_at_the_rows(&mut self) {
        let writes = self.sim.server.journal_mut().writes;
        if writes > self.seen_writes {
            self.seen_writes = writes;
            self.active.insert(self.sim.now.div_ceil(u64::from(PACE_MS)));
        }
    }

    pub fn rows(&mut self) -> Rows {
        let journal = self.sim.server.journal_mut();
        // every write is one row of the log and, now and then, the saved state with it
        let log = journal.writes - self.before.0;
        Rows { active: self.active.len() as u64, log, saved: journal.rows_written - self.before.1 - log }
    }

    /// What was refused to people who only did their work, in words. (Whatever the reason: their app had shown it as done.) Refused may be
    /// - what somebody did where they had no right any more, or not yet back: whose rights were changed, and the Gruppe that lost a Gebiet;
    /// - what a guest did after the end of their Lauf, by the stamp of it;
    /// - the admin's change of a Gebiet that its lead renamed at the same moment;
    /// - a sub-area a Helper took over without a network, while it was said to be done or they were counted elsewhere, and what they did in it: the
    ///   rules for collecting say so as they are now.
    pub fn wrongly_refused(&self) -> Vec<String> {
        let changed = [member_of(3, 2), member_of(4, 1), helper_no(3)];
        let lost_a_gebiet = lead_of(5)..lead_of(6);
        let mut wrong = Vec::new();
        for (p, phone) in self.sim.phones.iter().enumerate().filter(|(p, _)| !changed.contains(p)) {
            let forbidden = |reason: &Reason| matches!(reason, Reason::Forbidden { .. } | Reason::NotFound);
            let elsewhere = |reason: &Reason| matches!(reason, Reason::GebietFertig | Reason::Elsewhere);
            let turned_away = phone.notices.iter().any(|n| matches!(n, Notice::Rejected { body: Body::Collect(..), reason, .. } if elsewhere(reason)));
            let helper = (helper_no(0)..guest_no(0)).contains(&p);
            let guest = phone.who.access.grants.iter().any(|g| g.role == Role::Guest);
            for notice in &phone.notices {
                let right = match notice {
                    Notice::Rejected { body: Body::Collect(..), reason, .. } if elsewhere(reason) => true,
                    Notice::Rejected { reason: Reason::NotCollected, .. } => turned_away,
                    // (the rule knows only who was in the Lauf that was said to be done first: whoever says so later of theirs is told no, though it is)
                    Notice::Rejected { body: Body::Fertig(input), reason: Reason::Forbidden { .. }, .. } if helper => {
                        self.ended_before(&input.blatt, input.at.unwrap_or(u64::MAX))
                    }
                    Notice::Rejected { reason, .. } if forbidden(reason) => turned_away || lost_a_gebiet.contains(&p),
                    Notice::Rejected { body: Body::Note { note }, reason: Reason::RunEnded, .. } => {
                        (guest || helper) && self.after_the_end(&note.blatt, &note.rev)
                    }
                    Notice::Rejected { body: Body::Gebiet { .. }, reason: Reason::RevMismatch { .. }, .. } => p == admin_no(0),
                    // looked at below, with their stamps
                    Notice::Refused { .. } => true,
                    Notice::Rejected { .. } => false,
                    _ => true,
                };
                if !right {
                    wrong.push(format!("phone {p} ({}): {notice:?}", phone.who.principal));
                }
            }
            let ended = |g: &BlattId, op: &OpId| (guest || helper) && self.after_the_end(g, op);
            let marks = phone.refused.iter().filter(|(g, op, reason)| !(*reason == Reason::RunEnded && ended(g, op)));
            wrong.extend(marks.map(|m| format!("phone {p} ({}): {m:?}", phone.who.principal)));
        }
        wrong
    }

    /// Was it done after a Lauf of this Gebiet had ended?
    fn after_the_end(&self, g: &BlattId, op: &OpId) -> bool {
        op.decode().is_some_and(|c| self.ended_before(g, c.wall))
    }

    fn ended_before(&self, g: &BlattId, at: u64) -> bool {
        self.sim.server.world().laeufe.values().filter(|l| l.blatt == *g).filter_map(|l| l.ended_at).any(|end| end < at)
    }
}
