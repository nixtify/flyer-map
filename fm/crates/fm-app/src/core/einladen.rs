//! Making links to invite with: by the directory, or by the try-out Aktion on this device.
use super::{directory, now, Core, Server, INNER};
use fm_domain::Reason;
use fm_local::Local;
use fm_protocol::{Invite, Offer};
use leptos::prelude::Update;

impl Core {
    /// Make an invitation; `done` hears it with its code, or why there is none.
    pub fn invite(self, offer: Offer, done: impl FnOnce(Result<Invite, String>) + 'static) {
        if self.is_remote() {
            wasm_bindgen_futures::spawn_local(async move { done(directory::invite(self, offer).await) });
            return;
        }
        done(self.invite_here(|local| local.invite(offer, now())));
    }

    /// The Abhol-Link of the Aktion: the one there is, for whomever it was made, or the first.
    pub fn abhollink(self, done: impl FnOnce(Result<Invite, String>) + 'static) {
        if self.is_remote() {
            wasm_bindgen_futures::spawn_local(async move { done(directory::abhollink(self).await) });
            return;
        }
        done(self.invite_here(|local| local.abhollink(now())));
    }

    fn invite_here(self, make: impl FnOnce(&mut Local) -> Result<Invite, Reason>) -> Result<Invite, String> {
        let made = INNER.with(|i| match i.borrow_mut().as_mut().map(|inner| &mut inner.server) {
            Some(Server::Local(local)) => make(local),
            _ => Err(Reason::NotFound),
        });
        self.rev.update(|r| *r += 1);
        made.map_err(|r| crate::text::t().allgemein_geht_nicht(crate::model::words::reason(&r)))
    }
}
