//! Being out with a Lauf (FEATURES.md N5): the device says which Lauf the person is in, so that the others see who is out. The server keeps it
//! per connection and tells only what `fm_domain::judge::may_join` allows; the device says it again after every reconnect.
use crate::device::{Device, Do, Link};
use fm_protocol::ClientMsg;

impl Device {
    /// The person is out with this Lauf, or with none: the others see it. Said at once while the feed runs, and again after every reconnect
    /// (the server forgets it with the connection). Whether the person may be in it is the server's to say (`fm_domain::judge::may_join`): it
    /// tells nobody otherwise.
    pub fn join(&mut self, lauf: Option<fm_domain::LaufId>) -> Vec<Do> {
        if self.out.lauf == lauf {
            return Vec::new();
        }
        self.out.lauf = lauf.clone();
        if !self.leads() {
            self.wish = Some(lauf.clone());
        }
        let mut out = vec![Do::SaveOutbox];
        if self.link == Link::Live && self.leads() {
            out.push(Do::Send(ClientMsg::Presence { lauf }));
        }
        out
    }

    /// Whoever took a Gebiet over without a network may have come second: then the server put them into the Lauf that was there, and the one their
    /// device made up never began. They are out with the one they are in.
    pub(crate) fn follow(&mut self) -> Vec<Do> {
        if !self.leads() {
            return Vec::new();
        }
        let made_up = self.out.lauf.as_ref().is_some_and(|own| !self.seen.laeufe.contains_key(own));
        match self.seen.sammelt(&self.me.principal).filter(|_| made_up).map(|lauf| lauf.id.clone()) {
            Some(lauf) => self.join(Some(lauf)),
            None => Vec::new(),
        }
    }

    /// The person left the Gebiet: they are not out with the Lauf there any more.
    pub(crate) fn out_no_more(&mut self, gebiet: &fm_domain::GebietId) -> Vec<Do> {
        let there = self.out.lauf.as_ref().and_then(|l| self.seen.laeufe.get(l)).is_some_and(|l| l.blatt.gebiet == *gebiet);
        if there {
            self.join(None)
        } else {
            Vec::new()
        }
    }

    /// Is this the first the server says of the Lauf the person is out with, or of them being in it?
    pub(crate) fn is_news_of_mine(&self, lauf: &fm_domain::Lauf) -> bool {
        let me = &self.me.principal;
        let known = || self.base.world.laeufe.get(&lauf.id).is_some_and(|old| old.is_dabei(me));
        self.out.lauf.as_ref() == Some(&lauf.id) && (lauf.rev == 1 || (lauf.is_dabei(me) && !known()))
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
        if self.out.lauf.is_some() && self.leads() {
            out.push(Do::Send(ClientMsg::Presence { lauf: self.out.lauf.clone() }));
        }
        out
    }
}
