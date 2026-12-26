//! What an app of before left in the outbox. It could mark without a Lauf also where is distributed; such a mark is no longer taken, and none that somebody saw
//! take effect may be lost by an update.
use crate::device::Device;
use fm_domain::{judge::RESUME_WITHIN_MS, limits::MAX_MARKS, Action, BlattId, Body, Command, Join, LaufId, LaufIn, MarkIn};
use fm_rights::Aufgabe;
use std::collections::BTreeMap;

impl Device {
    /// The marks without a Lauf go into the one the person is out with there, or else into one of their own that lasted from the first to the last of them.
    pub(crate) fn bring_home(&mut self, now: u64) {
        for (blatt, marks) in self.take_bare() {
            let here = |id: &&LaufId| self.seen.laeufe.get(*id).is_some_and(|l| l.blatt == blatt) && self.may_join(id, now);
            // (whoever may not begin one had them seen by somebody who did: any they may be in)
            let any = || self.seen.laeufe.keys().find(here).filter(|_| !self.may_in(Action::StartRun, &blatt, now));
            let out_with = self.lauf().filter(here).or_else(any).cloned();
            let times = || marks.iter().filter_map(|m| m.op.decode()).map(|c| c.wall);
            let (first, last) = (times().min(), times().max());
            let own = out_with.is_none();
            let id = out_with.unwrap_or_else(|| LaufId::new(format!("lauf-{:x}-{}", first.unwrap_or(now), self.next_cid().as_str())));
            if own {
                let run = LaufIn { id: id.clone(), blatt: blatt.clone(), persons: 1, join: Join::Team, sonder: false, at: first };
                self.wait(Body::RunStart { run });
            }
            for part in marks.chunks(MAX_MARKS) {
                let marks = part.iter().map(|m| MarkIn { lauf: Some(id.clone()), ..m.clone() }).collect();
                self.wait(Body::Marks { blatt: blatt.clone(), marks });
            }
            // (one that is longer over than a day is ended by the server itself)
            if own && last.is_some_and(|last| last.saturating_add(RESUME_WITHIN_MS) > self.server_time(now)) {
                self.wait(Body::RunEnd { id, at: last });
            }
        }
        self.relay();
        self.look_ahead(now);
    }

    fn wait(&mut self, body: Body) {
        let cid = self.next_cid();
        self.out.queue.push(Command { cid, body });
    }

    /// Everything in the outbox that was distributed without a Lauf, taken out of it: gathered, waiting, or sent without an answer (whatever of that the server
    /// has already is not changed by hearing it again: a stamp counts once).
    fn take_bare(&mut self) -> BTreeMap<BlattId, Vec<MarkIn>> {
        let world = &self.seen;
        let distributed = |blatt: &BlattId| world.gebiet(&blatt.gebiet).and_then(|g| g.aufgabe(blatt)) == Some(Aufgabe::Verteilen);
        let mut bare: BTreeMap<BlattId, Vec<MarkIn>> = BTreeMap::new();
        let mut split = Vec::new();
        for command in self.out.inflight.iter_mut().chain(&mut self.out.queue) {
            if let Body::Marks { blatt, marks } = &mut command.body {
                if distributed(blatt) && marks.iter().any(|m| m.lauf.is_none()) {
                    bare.entry(blatt.clone()).or_default().extend(marks.extract_if(.., |m| m.lauf.is_none()));
                    split.push(command.cid.clone());
                }
            }
        }
        let empty = |c: &Command| matches!(&c.body, Body::Marks { marks, .. } if marks.is_empty());
        self.out.inflight.retain(|c| !empty(c));
        self.out.queue.retain(|c| !empty(c));
        for (blatt, marks) in self.out.marks.iter_mut().filter(|(blatt, _)| distributed(blatt)) {
            bare.entry(blatt.clone()).or_default().extend(marks.extract_if(.., |_, m| m.lauf.is_none()).map(|(_, m)| m));
        }
        // (what is left of a command is another one: under the old id the server would take it for a mistake)
        for old in split {
            let cid = self.next_cid();
            self.out.inflight.iter_mut().chain(&mut self.out.queue).filter(|c| c.cid == old).for_each(|c| c.cid = cid.clone());
        }
        self.out.marks.retain(|_, marks| !marks.is_empty());
        bare.retain(|_, marks| !marks.is_empty());
        bare
    }
}
