//! Doing what the device says. The try-out server answers at once (it is in the same process); the real one later, through the network
//! host, whose answers come back through [`Core::feed`].
use super::{remote, Core, Heard, Inner, Server};
use fm_client::{Do, Notice};

fn heard(notice: Notice) -> Heard {
    match notice {
        Notice::Rejected { reason, .. } | Notice::Refused { reason, .. } => Heard::No(reason),
        Notice::Later => Heard::Later,
        Notice::Shut => Heard::Shut,
        Notice::Update => Heard::Update,
    }
}

/// Do what the device says, until it says nothing more (bounded, so that a fault in a state machine cannot hang the page).
pub fn run(inner: &mut Inner, dos: Vec<Do>, at: u64, core: Core) -> Vec<Heard> {
    let mut told = Vec::new();
    let mut todo = dos;
    for _ in 0..64 {
        if todo.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for what in todo {
            fm_diag::count(do_name(&what), 1);
            if let Do::Tell(notice) = what {
                note(&notice);
                let heard = heard(notice);
                if let Server::Remote(r) = &inner.server {
                    r.pass_on(&heard);
                }
                told.push(heard);
                continue;
            }
            match &mut inner.server {
                Server::Remote(r) => told.extend(remote::carry_out(r, core, what, &inner.device)),
                Server::Local(local) => match what {
                    Do::Connect => {
                        next.extend(inner.device.connected());
                        for msg in local.connect(at) {
                            next.extend(inner.device.frame(msg, at));
                        }
                    }
                    Do::Send(msg) => {
                        for back in local.send(msg, at) {
                            next.extend(inner.device.frame(back, at));
                        }
                    }
                    Do::FetchSnapshot => match local.snapshot(at) {
                        Ok(s) => next.extend(inner.device.got_snapshot(s, at)),
                        Err(r) => next.extend(inner.device.refused(None, &r, at)),
                    },
                    Do::FetchSheet(g) => match local.sheet(&g, at) {
                        Ok(p) => next.extend(inner.device.got_sheet(p, at)),
                        Err(r) => next.extend(inner.device.refused(Some(&g), &r, at)),
                    },
                    // (nobody is ever put out of the try-out)
                    Do::HandIn(_) => next.extend(inner.device.handed_in(None, at)),
                    // the try-out Aktion lives in memory: there is nothing to keep across a reload
                    Do::SaveOutbox | Do::SaveBase | Do::Tell(_) => {}
                },
            }
        }
        todo = next;
    }
    told
}

/// What the device asked for, as a counter of the diagnostics.
fn do_name(what: &Do) -> &'static str {
    match what {
        Do::Connect => "sync.connect",
        Do::Send(_) => "sync.send",
        Do::HandIn(_) => "sync.hand_in",
        Do::FetchSnapshot => "sync.fetch.snapshot",
        Do::FetchSheet(_) => "sync.fetch.sheet",
        Do::SaveOutbox => "store.save.outbox",
        Do::SaveBase => "store.save.base",
        Do::Tell(_) => "sync.notice",
    }
}

/// What the person is told, in the log too (the reason as its code, never the text of the edit).
fn note(notice: &fm_client::Notice) {
    use fm_client::Notice;
    let (code, level, text) = match notice {
        Notice::Rejected { .. } => ("sync.rejected", fm_diag::Level::Warn, "Änderung vom Server abgelehnt"),
        Notice::Refused { .. } => ("sync.refused", fm_diag::Level::Warn, "Markierung vom Server abgelehnt"),
        Notice::Update => ("sync.update", fm_diag::Level::Warn, "Server spricht ein neueres Protokoll"),
        Notice::Shut => ("sync.shut", fm_diag::Level::Warn, "Kein Zugang mehr zur Aktion"),
        Notice::Later => ("sync.later", fm_diag::Level::Warn, "Server für heute ausgelastet"),
    };
    fm_diag::count(code, 1);
    let why = match notice {
        Notice::Rejected { reason, .. } | Notice::Refused { reason, .. } => format!("{reason:?}").split([' ', '{', '(']).next().unwrap_or("").to_string(),
        _ => String::new(),
    };
    fm_diag::emit(level, "sync", Some(code), text, &[("why", why.into())]);
}
