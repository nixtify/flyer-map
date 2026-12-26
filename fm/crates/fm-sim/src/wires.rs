//! What travels between the phones and the server: frames, fetches and their answers, connections that open and end, and the storing of a beat.
use crate::{
    phone::{Arrival, Fetch},
    Sim,
};
use fm_aktion::{Fault, Out, Read};
use fm_client::{Do, Notice};
use fm_domain::Body;
use fm_protocol::{ClientFrame, ServerMsg};

impl Sim {
    pub(crate) fn route(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Store(id, state) => {
                    self.kept.insert(id, state);
                }
                Out::Send(id, msg) => {
                    if let Some(phone) = self.phones.iter_mut().find(|p| p.conn == Some(id)) {
                        if let ServerMsg::Answers { answers, .. } = &msg {
                            phone.says(answers);
                        }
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
    pub(crate) fn hang_up(&mut self, p: usize, lost: bool) {
        let now = self.clock(p);
        let Some(id) = self.phones[p].conn.take() else { return };
        self.channel.disconnect(id);
        self.kept.remove(&id);
        self.phones[p].up.clear();
        if lost {
            self.phones[p].down.clear();
        }
        // what was already sent to it still arrives; then the phone sees the channel close
        while self.deliver_down(p) {}
        let dos = self.phones[p].device.disconnected(now);
        self.perform(p, dos);
    }

    /// A phone opens its channel anew while the old one is still there: that one is gone, with everything on the way, and nobody tells the device.
    pub(crate) fn replace(&mut self, p: usize) {
        let Some(old) = self.phones[p].conn.take() else { return };
        self.channel.disconnect(old);
        self.kept.remove(&old);
        self.phones[p].up.clear();
        self.phones[p].down.clear();
    }

    pub(crate) fn perform(&mut self, p: usize, dos: Vec<Do>) {
        for what in dos {
            match what {
                Do::Connect => {
                    self.replace(p);
                    if self.phones[p].offline || self.rough && self.rng.chance(25) {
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
                Do::SaveOutbox => self.phones[p].save_outbox(),
                Do::SaveBase => {
                    // "soon": sometimes the app dies before
                    if !self.rough || self.rng.chance(60) {
                        self.phones[p].disk_base = Some(self.phones[p].device.base().clone());
                        self.phones[p].save_outbox();
                    }
                }
                Do::Tell(notice) => {
                    let phone = &mut self.phones[p];
                    match &notice {
                        Notice::Rejected { body: Body::Marks { blatt, marks }, .. } => {
                            for m in marks {
                                let key = (blatt.clone(), m.key.clone());
                                if phone.made.get(&key).is_some_and(|(op, _)| *op == m.op) {
                                    phone.made.remove(&key);
                                }
                            }
                        }
                        Notice::Refused { blatt, key, reason } => phone.told_of(blatt, key, reason),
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

    pub(crate) fn commit(&mut self) {
        if self.rough && self.rng.chance(6) {
            self.server.journal_mut().fail_in = Some((1, if self.rng.chance(30) { Fault::Quota } else { Fault::Failed("sim".into()) }));
            self.count("storage faults");
        }
        // now and then it is gone for longer: the state cannot be read again either, until the next command comes
        self.server.journal_mut().down = self.rough && self.rng.chance(1);
        let outs = self.channel.commit(&mut self.server, self.now);
        if std::mem::take(&mut self.server.journal_mut().down) {
            self.count("storage outages");
        }
        if self.server.journal_mut().fail_in.take().is_none() && self.stats.get("storage faults") != self.stats.get("armed") {
            self.count("storage faults felt");
        }
        *self.stats.entry("armed").or_default() = self.stats.get("storage faults").copied().unwrap_or(0);
        self.read_log();
        self.route(outs);
    }

    pub(crate) fn fetch(&mut self, p: usize) {
        let Some(fetch) = self.phones[p].fetches.pop_front() else { return };
        if self.phones[p].offline || self.rough && self.rng.chance(20) {
            return self.count("fetches lost");
        }
        // the host stores the open beat before it answers, when it must (fm-edge, `serve`)
        let early = match fetch {
            Fetch::HandIn(_) => false,
            Fetch::Snapshot => self.server.store_first(Read::World),
            Fetch::Sheet(_) => self.server.store_first(Read::Stored),
        };
        if early {
            self.commit();
        }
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
                    self.phones[p].says(&answers);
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
    pub(crate) fn arrive(&mut self, p: usize) {
        // answers overtake each other: every fetch is a request of its own
        let at = self.rng.below(self.phones[p].arriving.len().max(1));
        let Some(arrival) = self.phones[p].arriving.remove(at) else { return };
        if let Arrival::HandedIn(Some(answers)) = &arrival {
            self.phones[p].hears(answers);
        }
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

    pub(crate) fn tick(&mut self, p: usize) {
        let now = self.clock(p);
        let dos = self.phones[p].device.tick(now);
        self.perform(p, dos);
    }

    /// The oldest frame a phone sent reaches the server.
    pub(crate) fn deliver_up(&mut self, p: usize) -> bool {
        let phone = &mut self.phones[p];
        let (Some(id), Some(msg)) = (phone.conn, phone.up.pop_front()) else { return false };
        let outs = self.channel.frame(&mut self.server, id, ClientFrame::new(msg), self.now);
        self.route(outs);
        true
    }

    /// The oldest frame for a phone reaches it.
    pub(crate) fn deliver_down(&mut self, p: usize) -> bool {
        let Some(msg) = self.phones[p].down.pop_front() else { return false };
        if let ServerMsg::Answers { answers, .. } = &msg {
            self.phones[p].hears(answers);
        }
        let now = self.clock(p);
        let dos = self.phones[p].device.frame(msg, now);
        self.perform(p, dos);
        true
    }

    /// Somebody changed what the person of this phone holds: the edge drops their connections.
    pub(crate) fn kick(&mut self, p: usize) {
        let outs = self.channel.kick(&self.phones[p].who.principal, None);
        self.route(outs);
        self.count("rights changed");
    }

    /// The host puts out whoever may no longer be here (a grant ran out).
    pub(crate) fn sweep(&mut self) {
        let outs = self.channel.sweep(&self.server, self.now);
        self.route(outs);
    }
}
