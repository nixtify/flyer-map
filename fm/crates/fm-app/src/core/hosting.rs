//! Opening an Aktion of the real server, and the ways the network host reaches the device and what it keeps.
use super::{directory, now, remote, store, Core, Heard, Inner, Server, INNER};
use fm_client::{Device, Do};
use leptos::prelude::*;
use std::{cell::Cell, collections::HashMap};

thread_local! {
    /// Counts the times an Aktion was opened: an opening that finishes after a newer one gives way.
    static JOINS: Cell<u64> = const { Cell::new(0) };
}

impl Core {
    /// Open an Aktion of the real server as `me`, with what this device kept of it (the copy is read from IndexedDB, so this finishes a
    /// moment later; a second `join` meanwhile wins).
    pub fn join(self, aktion: directory::AktionRow, me: directory::Me) {
        directory::remember(&aktion, &me);
        let ticket = JOINS.with(|j| {
            j.set(j.get() + 1);
            j.get()
        });
        wasm_bindgen_futures::spawn_local(async move {
            let mut remote = remote::Remote::new(aktion.id.clone(), aktion.org_id.clone(), aktion.name, me.id.clone());
            let base = store::base(&remote.key("base"), &remote.key("stale")).await;
            if JOINS.with(|j| j.get()) != ticket {
                return;
            }
            let out = remote.start_from();
            remote.stored_cursor = base.as_ref().map_or(0, |b| b.cursor);
            remote.stored = out.clone().unwrap_or_default();
            let at = now();
            let frame = fm_domain::Frame {
                org: fm_domain::OrgId::new(aktion.org_id),
                aktion: fm_domain::AktionId::new(aktion.id),
                limits: fm_domain::Limits::default(),
            };
            // a name of its own at every start: two tabs, or two starts, never give the same stamp
            let node = format!("w{}x{}", at % 1_000_000_000, (js_sys::Math::random() * 1e6) as u32);
            let mut device = Device::new(frame, fm_domain::Caller::new(&me.id, me.access), &node, fm_client::Config::default(), base, out, at);
            // it follows until the browser says that no other tab leads, which it does at once if there is none
            let dos = if remote.sit_down(self, &node) {
                device.step_back(remote.stored.clone(), remote.stored.clone(), at);
                remote.notes().iter().for_each(|(_, note)| device.heed(note));
                Vec::new()
            } else {
                device.lead(remote.stored.clone(), at)
            };
            INNER.with(|i| {
                *i.borrow_mut() = Some(Inner {
                    server: Server::Remote(Box::new(remote)),
                    device,
                    grounds: HashMap::new(),
                    grounding: Default::default(),
                    unusable: HashMap::new(),
                    next_beat: at,
                    minute: at / super::MINUTE_MS,
                })
            });
            self.persona.set(None);
            self.running.set(true);
            self.feed(|_, _| dos);
            self.pulse();
            directory::refresh(self);
        });
    }

    /// Is the Aktion the real one (else the try-out)?
    pub fn is_remote(self) -> bool {
        self.peek(|i| matches!(i.server, Server::Remote(_))).unwrap_or(false)
    }

    /// Something came back from the network: tell the device, and do what it says.
    pub fn feed(self, f: impl FnOnce(&mut Inner, u64) -> Vec<Do>) {
        let _ = self.change(|inner, at| ((), f(inner, at)));
    }

    /// Change what the network host keeps (pieces, people), and let the screens look again.
    /// Ask the directory again for the people of the real Aktion, at most every ten seconds (the try-out answers at once): someone may have
    /// joined since the list was loaded (FEATURES.md B9).
    pub fn refresh_people(self) {
        const EVERY: u64 = 10_000;
        let now = super::now();
        let Some((since, later)) = self.peek_remote(|r| (now.saturating_sub(r.people_at), r.people_later)) else { return };
        if since >= EVERY {
            self.with_remote(|r| r.people_at = now);
            directory::refresh(self);
        } else if !later {
            // asked too soon after the last time: asked once more when the time has passed, not dropped
            self.with_remote(|r| r.people_later = true);
            leptos::prelude::set_timeout(
                move || {
                    self.with_remote(|r| r.people_later = false);
                    self.refresh_people();
                },
                std::time::Duration::from_millis(EVERY - since),
            );
        }
    }

    /// The person did something in this tab: a new start of the app goes on with the Lauf they are out with here.
    pub(super) fn keep_lauf(self) {
        INNER.with(|i| {
            if let Some(Inner { server: Server::Remote(r), device, .. }) = i.borrow_mut().as_mut() {
                // (never ahead of the outbox, which may hold the command that starts it)
                if store::outbox_safe() {
                    r.keep_lauf(&device.outbox().lauf, true);
                }
            }
        });
    }

    pub fn with_remote(self, f: impl FnOnce(&mut remote::Remote)) {
        INNER.with(|i| {
            if let Some(Inner { server: Server::Remote(r), .. }) = i.borrow_mut().as_mut() {
                f(r);
            }
        });
        self.rev.update(|r| *r += 1);
    }

    pub fn peek_remote<T>(self, f: impl FnOnce(&remote::Remote) -> T) -> Option<T> {
        self.peek(|i| match &i.server {
            Server::Remote(r) => Some(f(r)),
            Server::Local(_) => None,
        })
        .flatten()
    }

    pub fn say(self, text: &str) {
        self.heard.set(Some((now(), Heard::Said(text.to_string()))));
    }

    /// Something went well: said quietly, not as a message (FEATURES.md U9).
    pub fn say_done(self, text: &str) {
        self.heard.set(Some((now(), Heard::Done(text.to_string()))));
    }
}
