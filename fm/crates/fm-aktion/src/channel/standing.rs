//! Whether who is connected still may be. The directory tells the Aktion when a session or a grant ends, but a message can be lost, and a
//! connection can outlive many days. So the host asks the directory again about everybody who is connected, before it carries anything to or from
//! them, and what is no longer so is closed here.
use super::{Channel, Conn, Out};
use fm_rights::{AccessSet, Grant};
use std::collections::BTreeMap;

/// So long the directory's last word on a connection holds.
pub const HOLDS_MS: u64 = 60_000;
/// So long it holds when the directory does not answer. After that nobody is served on an old word: the device goes on by itself and comes back.
pub const HOLDS_UNANSWERED_MS: u64 = 5 * 60_000;
/// A directory that did not answer is not asked again with every frame.
const AGAIN_MS: u64 = 10_000;

impl Conn {
    /// The grants that count now: one that has run out is the same as none (what follows from that is the rules' to say).
    fn holds(&self, access: &AccessSet, now: u64) -> bool {
        let active = |a: &AccessSet| a.active(now).cloned().collect::<Vec<Grant>>();
        active(&self.caller.access) == active(access)
    }
}

impl Channel {
    /// Is it time to ask the directory? Then about everybody at once: that is one question a minute, however many are connected.
    pub fn asks(&mut self, now: u64) -> bool {
        let due = now >= self.ask_after && self.conns.values().any(|c| c.confirmed + HOLDS_MS <= now);
        if due {
            self.ask_after = now + AGAIN_MS;
        }
        due
    }

    /// The directory's answer: what the person of each connection may do here (`None`, or not in it: the session has ended). Who may do something
    /// else than before is closed as well, as with a kick: the device comes back and starts from what holds now.
    pub fn confirm(&mut self, standing: &BTreeMap<u64, Option<AccessSet>>, now: u64) -> Vec<Out> {
        let holds = |id: &u64, c: &Conn| standing.get(id).and_then(Option::as_ref).is_some_and(|access| c.holds(access, now));
        let over: Vec<u64> = self.conns.iter().filter(|(id, c)| !holds(id, c)).map(|(id, _)| *id).collect();
        let mut out = self.drop_all(over);
        for (id, conn) in &mut self.conns {
            conn.confirmed = now;
            out.push(Out::Store(*id, conn.state()));
        }
        out
    }

    /// The directory did not answer.
    pub fn unanswered(&mut self, now: u64) -> Vec<Out> {
        let over = self.conns.iter().filter(|(_, c)| c.confirmed + HOLDS_UNANSWERED_MS <= now).map(|(id, _)| *id).collect();
        self.drop_all(over)
    }
}
