//! What each kind of person does on such a day. A new thing people can do gets a line in [`Sim::handgriff`] and a function here; what must hold in the
//! end (`proof.rs`) does not change with it.
use crate::{people::go_out, Sim};
use fm_domain::{note::Flag, Action, BlattId, Body, CollectIn, FertigIn, GebietId, GebietIn, Join, Key, LaufId, LaufIn, LaufStatus, Sammelstand, Status};
use fm_rights::Role;
use fm_testkit::house;

/// Houses that everybody in a Gebiet works on.
const SHARED: usize = 120;
/// Houses only this phone touches: an edit lost there stays lost, and is seen.
const OWN: usize = 200;

impl Sim {
    /// Somebody does the next thing with their phone.
    pub(crate) fn handgriff(&mut self, p: usize) {
        let role = self.phones[p].first.grants[0].role;
        match (role, self.rng.below(100)) {
            (_, 0..=5) => self.look(p),
            (Role::Viewer, _) => {}
            (Role::Lead, 6..=17) => self.lead_a_lauf(p),
            (Role::Lead, 18..=20) => self.rename(p),
            (Role::Member, 6..=8) => self.join_another(p),
            (Role::Helper, 6..=9) => self.collect_or_leave(p),
            (_, 90..=95) => self.write_a_note(p),
            (Role::Admin, 6..=60) => {}
            _ => self.go_from_house_to_house(p),
        }
        self.count("acts");
    }

    /// The sheets this person may do that in, as far as the phone knows.
    fn mine(&self, p: usize, action: Action) -> Vec<BlattId> {
        let (now, device) = (self.clock(p), &self.phones[p].device);
        let sheets = device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.blaetter());
        sheets.map(|(_, blatt)| blatt).filter(|b| device.may_in(action, b, now)).collect()
    }

    /// Open another Gebiet, and close one when three are open.
    fn look(&mut self, p: usize) {
        let mine = self.mine(p, Action::Read);
        if mine.is_empty() {
            return;
        }
        let (now, next) = (self.clock(p), self.rng.pick(&mine).clone());
        let phone = &mut self.phones[p];
        let mut dos = Vec::new();
        if phone.open.len() >= 3 {
            if let Some(old) = phone.open.pop_first() {
                dos.extend(phone.device.close(&old));
            }
        }
        dos.extend(phone.device.open(&next, now));
        phone.open.insert(next);
        self.perform(p, dos);
    }

    /// One to three houses in one go, mostly where the person is out with a Lauf.
    fn go_from_house_to_house(&mut self, p: usize) {
        let mine = self.mine(p, Action::Mark);
        if mine.is_empty() {
            // a Helper has nowhere to go before they have taken a sub-area over
            if self.phones[p].first.grants[0].role == Role::Helper {
                self.collect_or_leave(p);
            }
            return;
        }
        let device = &self.phones[p].device;
        let out_with = device.lauf().and_then(|l| device.world().laeufe.get(l)).map(|l| l.blatt.clone()).filter(|b| mine.contains(b));
        let blatt = match out_with {
            Some(blatt) if self.rng.chance(85) => blatt,
            _ => self.rng.pick(&mine).clone(),
        };
        let status = *self.rng.pick(&[Status::Completed, Status::Completed, Status::Completed, Status::ALL[0], Status::ALL[2], Status::ALL[3]]);
        let n = 1 + self.rng.below(3);
        let keys: Vec<Key> = (0..n).map(|_| self.a_house(p)).collect();
        let now = self.clock(p);
        let run = LaufId::new(format!("{}-{}", self.phones[p].who.principal, self.now));
        let mut dos = go_out(&mut self.phones[p].device, &blatt, run, now);
        dos.extend(self.phones[p].mark(&blatt, &keys, status, now));
        self.perform(p, dos);
    }

    fn a_house(&mut self, p: usize) -> Key {
        house(if self.rng.chance(40) { self.rng.below(SHARED) } else { 1_000 * (p + 1) + self.rng.below(OWN) })
    }

    fn write_a_note(&mut self, p: usize) {
        let mine = self.mine(p, Action::Annotate);
        if mine.is_empty() {
            return;
        }
        let (now, blatt, key) = (self.clock(p), self.rng.pick(&mine).clone(), self.a_house(p));
        let done = self.phones[p].device.note(None, &blatt, &key, Some(Flag::Info), "Hinweis", None, false, now);
        self.perform(p, done.map(|(_, dos)| dos).unwrap_or_default());
    }

    /// The Läufe under way this person may be in.
    fn laeufe(&self, p: usize) -> Vec<LaufId> {
        let (now, device) = (self.clock(p), &self.phones[p].device);
        device.world().laeufe.keys().filter(|l| device.may_join(l, now)).cloned().collect()
    }

    fn join_another(&mut self, p: usize) {
        let there = self.laeufe(p);
        if !there.is_empty() {
            let lauf = self.rng.pick(&there).clone();
            let now = self.clock(p);
            let dos = self.phones[p].device.join(Some(lauf), now);
            self.perform(p, dos);
        }
    }

    /// Start a Lauf in one of the own Gebiete, count the people again, pause, or end one the lead started.
    fn lead_a_lauf(&mut self, p: usize) {
        let me = self.phones[p].who.principal.clone();
        let own = |l: &fm_domain::Lauf| l.by == me && l.status == LaufStatus::Active;
        let mine: Vec<LaufId> = self.phones[p].device.world().laeufe.values().filter(|l| own(l)).map(|l| l.id.clone()).collect();
        if mine.is_empty() {
            let places = self.mine(p, Action::StartRun);
            if places.is_empty() {
                return;
            }
            let id = LaufId::new(format!("{me}-{}", self.now));
            let run = LaufIn { id: id.clone(), blatt: self.rng.pick(&places).clone(), persons: 2, join: Join::Team, sonder: false, at: None };
            self.command(p, Body::RunStart { run });
            let now = self.clock(p);
            let dos = self.phones[p].device.join(Some(id), now);
            return self.perform(p, dos);
        }
        let id = self.rng.pick(&mine).clone();
        let body = match self.rng.below(10) {
            0..=4 => Body::RunUpdate { id, persons: Some(1 + self.rng.below(9) as u16), join: None, paused: None, at: None },
            5..=7 => Body::RunUpdate { id, persons: None, join: None, paused: Some(self.rng.chance(50)), at: None },
            _ => Body::RunEnd { id, at: None },
        };
        self.command(p, body);
    }

    fn rename(&mut self, p: usize) {
        let now = self.clock(p);
        let device = &self.phones[p].device;
        let mine: Vec<_> =
            device.world().gebiete.values().filter(|h| !h.deleted && device.may(Action::DrawArea, &h.value.id, now)).map(|h| GebietIn::of(&h.value)).collect();
        if !mine.is_empty() {
            let name = format!("Gebiet {}", self.rng.below(1_000));
            let gebiet = GebietIn { name, ..self.rng.pick(&mine).clone() };
            self.command(p, Body::Gebiet { gebiet });
        }
    }

    /// A Helper takes a sub-area over, or joins those who did; and leaves it again, or says that it is done.
    fn collect_or_leave(&mut self, p: usize) {
        let me = self.phones[p].who.principal.clone();
        let world = self.phones[p].device.world();
        if let Some(lauf) = world.sammelt(&me) {
            let (blatt, alone) = (lauf.blatt.clone(), lauf.dabei().count() == 1);
            return match self.rng.below(100) {
                0..=39 => self.command(p, Body::Release { gebiet: blatt.gebiet, at: None }),
                40..=59 if alone => self.command(p, Body::Fertig(FertigIn { blatt, fertig: true, at: None, geschaetzt: 0 })),
                _ => {}
            };
        }
        let of = |fertig: bool| {
            let all = world.gebiete.values().filter(|h| !h.deleted && h.value.parent.is_some()).map(|h| &h.value);
            all.filter(|g| (world.sammelstand(g) == Some(Sammelstand::Fertig)) == fertig).map(|g| g.id.clone()).collect::<Vec<_>>()
        };
        let there = of(false);
        // what they said was done and was not: only who said it may take that back
        let back = |g: GebietId| Body::Fertig(FertigIn { blatt: BlattId::own(&g), fertig: false, at: None, geschaetzt: 0 });
        let mine = of(true).into_iter().map(back).find(|body| self.phones[p].device.check(body, self.clock(p)).is_ok());
        if let Some(body) = mine {
            self.command(p, body);
        } else if !there.is_empty() {
            let (gebiet, lauf) = (self.rng.pick(&there).clone(), LaufId::new(format!("{me}-{}", self.now)));
            let persons = 1 + self.rng.below(3) as u16;
            self.command(p, Body::Collect(CollectIn { gebiet, lauf: lauf.clone(), persons, at: None }));
            // out with it: the one that was there already, if there was one
            let lauf = self.phones[p].device.world().sammelt(&me).map_or(lauf, |l| l.id.clone());
            let now = self.clock(p);
            let dos = self.phones[p].device.join(Some(lauf), now);
            self.perform(p, dos);
        }
    }

    pub(crate) fn command(&mut self, p: usize, body: Body) {
        let now = self.clock(p);
        let dos = self.phones[p].device.act(body, now).1;
        self.perform(p, dos);
    }
}
