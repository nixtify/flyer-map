//! What the people in the simulation do with their phones.
use crate::Sim;
use fm_client::{Device, Do};
use fm_domain::{BlattId, Body, Join, Key, LaufId, LaufIn};
use fm_rights::{Capability, Grant, Role};
use fm_testkit::{blatt, held_in, house, random_body};

/// Whoever wants to mark where it takes a Lauf goes with the one under way, or starts one if they may.
fn go_out(device: &mut Device, blatt: &BlattId, new: LaufId, now: u64) -> Vec<Do> {
    if device.marks_in(blatt, now) {
        return Vec::new();
    }
    let under_way = device.world().laeufe.values().find(|l| l.blatt == *blatt && device.may_join(&l.id, now)).map(|l| l.id.clone());
    let (lauf, mut dos) = match under_way {
        Some(lauf) => (lauf, Vec::new()),
        None => {
            let run = LaufIn { id: new.clone(), blatt: blatt.clone(), persons: 1, join: Join::Team, sonder: false, at: None };
            let (_, dos) = device.act(Body::RunStart { run }, now);
            if !device.may_join(&new, now) {
                return dos;
            }
            (new, dos)
        }
    };
    dos.extend(device.join(Some(lauf), now));
    dos
}

impl Sim {
    /// The person does something: marks, writes a note, opens a Gebiet, or (those who may) changes the world.
    pub(crate) fn act(&mut self, p: usize) {
        let now = self.clock(p);
        let world = self.phones[p].device.world().clone();
        if self.rng.chance(15) {
            let g = blatt(self.rng.pick(&["a1", "a1!e", "a2", "a2!e", "h1", "h2"]));
            let phone = &mut self.phones[p];
            let dos = if self.rng.chance(80) {
                if phone.device.may_in(fm_domain::Action::Read, &g, now) {
                    phone.open.insert(g.clone());
                }
                phone.device.open(&g, now)
            } else {
                phone.open.remove(&g);
                phone.device.close(&g)
            };
            return self.perform(p, dos);
        }
        if self.rng.chance(4) {
            // out with a Lauf, or home again
            let laeufe: Vec<_> = world.laeufe.keys().cloned().collect();
            let lauf = (!laeufe.is_empty() && self.rng.chance(80)).then(|| self.rng.pick(&laeufe).clone());
            let dos = self.phones[p].device.join(lauf, now);
            return self.perform(p, dos);
        }
        let who = self.phones[p].who.clone();
        let counts = |g: &str, keys: Option<&[Key]>| held_in(|blatt| self.phones[p].device.sheet(blatt), g, keys);
        let server_now = self.now;
        let body = random_body(&mut self.rng, &world, server_now, &who, &counts);
        let mut wide = (self.rng.chance(50), self.rng.below(4_000));
        // people mostly work where they may: four times out of five a mark goes to a sheet the phone believes its person may mark in
        let sheets = world.gebiete.values().flat_map(|h| h.value.blaetter()).map(|(_, blatt)| blatt);
        let mine: Vec<BlattId> = sheets.filter(|b| self.phones[p].device.may_in(fm_domain::Action::Mark, b, now)).collect();
        let own = (!mine.is_empty() && self.rng.chance(80)).then(|| self.rng.pick(&mine).clone());
        let run = LaufId::new(format!("out-{}-{}", self.now, self.rng.below(1 << 20)));
        let phone = &mut self.phones[p];
        let dos = match body {
            Body::Marks { blatt, marks } => {
                let blatt = own.unwrap_or(blatt);
                let mut dos = go_out(&mut phone.device, &blatt, run, now);
                for m in marks {
                    // half of the marks go to houses hardly anybody else touches: an edit that is lost there stays lost and is seen
                    let key = if wide.0 { house(100 + wide.1) } else { m.key };
                    wide = (!wide.0, wide.1 / 7 + 13);
                    if let Ok(more) = phone.device.mark(&blatt, std::slice::from_ref(&key), m.status, now) {
                        let stamp = phone.device.outbox().marks[&blatt][&key].op.clone();
                        assert!(phone.newest.as_ref().is_none_or(|before| *before < stamp), "{}: a stamp that is not later than the one before", phone.name);
                        phone.newest = Some(stamp.clone());
                        phone.made.insert((blatt.clone(), key), (stamp, m.status));
                        dos.extend(more);
                    }
                }
                dos
            }
            Body::Note { note } => phone
                .device
                .note(Some(note.id), &note.blatt, &note.key, note.flag, &note.text, note.pin.as_ref(), note.deleted, now)
                .map(|(_, dos)| dos)
                .unwrap_or_default(),
            other => phone.device.act(other, now).1,
        };
        self.count("acts");
        self.perform(p, dos);
    }

    /// Somebody who may changes what the person holds: a capability less, one more, only to look, or what they came with. The edge knows it on every
    /// phone of theirs from the next request on, and their connections are dropped.
    pub(crate) fn change_rights(&mut self, p: usize) {
        let (principal, mut access) = (self.phones[p].who.principal.clone(), self.phones[p].first.clone());
        match self.rng.below(6) {
            0 => access.grants[0].minus.push(Capability::Mark),
            1 => access.grants[0].plus.push(Capability::DrawArea),
            2 => access.grants = vec![Grant::new(Role::Viewer, access.grants[0].scope.clone())],
            _ => {}
        }
        for phone in self.phones.iter_mut().filter(|phone| phone.who.principal == principal) {
            phone.who.access = access.clone();
        }
        let outs = self.channel.kick(&principal, None);
        self.route(outs);
        self.count("rights changed");
    }

    /// Where a phone stands, for a failure message.
    pub fn describe(&self, p: usize) -> String {
        let phone = &self.phones[p];
        let out = phone.device.outbox();
        format!(
            "{} ({}): conn {:?} subscribed {:?} live {} cursor {} asking {} | gathered {} queue {} inflight {} settling {:?} | up {} down {} fetches {} arriving {} | last notices {:?}",
            phone.name,
            phone.who.principal,
            phone.conn,
            phone.conn.and_then(|id| self.channel.is_subscribed(id)),
            phone.device.is_live(),
            phone.device.cursor(),
            phone.device.asking(),
            out.marks.values().map(|m| m.len()).sum::<usize>() + out.notes.len(),
            out.queue.len(),
            out.inflight.len(),
            out.settling.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
            phone.up.len(),
            phone.down.len(),
            phone.fetches.len(),
            phone.arriving.len(),
            phone.notices.iter().rev().take(3).collect::<Vec<_>>(),
        )
    }
}
