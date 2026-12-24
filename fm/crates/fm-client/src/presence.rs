//! Being out with a Lauf (FEATURES.md N5): the device says which Lauf the person is in, so that the others see who is out. The server keeps it
//! per connection and tells only what `fm_domain::judge::may_join` allows; the device says it again after every reconnect.
use crate::device::{Device, Do, Link};
use fm_domain::Body;
use fm_protocol::ClientMsg;

impl Device {
    /// The person is out with this Lauf, or with none: the others see it. Said at once while the feed runs, and again after every reconnect
    /// (the server forgets it with the connection). Whether the person may be in it is the server's to say (`fm_domain::judge::may_join`): it
    /// tells nobody otherwise. A Sonderänderung is over when its person turns to something else.
    pub fn join(&mut self, lauf: Option<fm_domain::LaufId>, now: u64) -> Vec<Do> {
        if self.out.lauf == lauf {
            return Vec::new();
        }
        let alone = self.lauf().filter(|id| self.seen.laeufe.get(*id).is_some_and(|l| l.sonder)).cloned();
        if let Some(id) = alone {
            self.act(Body::RunEnd { id, at: None }, now);
        }
        self.out.lauf = lauf.clone();
        let mut out = vec![Do::SaveOutbox];
        if self.link == Link::Live {
            out.push(Do::Send(ClientMsg::Presence { lauf }));
        }
        out
    }

    /// From now on what is marked in the Gebiet of this ended Lauf is added to it; with `None`, no more. (The others are told nothing: nobody is out.)
    pub fn add_to(&mut self, lauf: Option<fm_domain::LaufId>, now: u64) -> Result<(), fm_domain::Reason> {
        if let Some(lauf) = &lauf {
            fm_domain::judge::may_add(&self.seen, &self.ctx(now), lauf)?;
        }
        self.adding = lauf;
        Ok(())
    }

    /// Start the feed from what the device holds, and say again which Lauf the person is out with.
    pub(crate) fn subscribe(&self) -> Vec<Do> {
        let mut out = vec![Do::Send(ClientMsg::Subscribe { since: Some(self.base.cursor) })];
        if self.out.lauf.is_some() {
            out.push(Do::Send(ClientMsg::Presence { lauf: self.out.lauf.clone() }));
        }
        out
    }
}
