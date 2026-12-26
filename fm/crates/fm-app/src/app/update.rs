//! New versions of the app: looked for at the start, on coming back to it and every ten minutes, loaded in the background, and taken when
//! it interrupts nobody (`model/update.rs`). Edits lie in the outbox on the device before and after; the Aktion that was open opens again.
use super::{
    state::{Form, Locate, Ui},
    unsaved::{begun, writing},
};
use crate::{
    core::{kept_on_device, store, Core, Server},
    model::{
        update::{next, Moment, Next},
        words,
    },
    platform::worker::{self, Looked},
    screens::meldung::{is_reporting, unsent},
    text::t,
    ui::Snack,
};
use leptos::prelude::*;
use std::time::Duration;

const LOOK: Duration = Duration::from_secs(600);
/// While one waits: is this a good moment?
const TRY: Duration = Duration::from_secs(5);
/// The Aktion to open again after the change (`sessionStorage`: only this tab, only once).
const RESUME: &str = "fm-resume";
/// The app is changing its version without asking (`sessionStorage`, for the page that comes next).
const CHANGED: &str = "fm-changed";

/// What came of looking for a newer version by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Newest,
    Loading,
    /// It is there and offered.
    There,
    /// It is there, but words that somebody typed would be lost.
    Typing,
    /// It is there, but a Meldung is begun and not sent.
    Reporting,
    /// It is there, but the device has no room for edits that are not sent yet.
    Full,
    Broken,
    NoAnswer,
}

/// What is known about the version that waits.
#[derive(Clone, Copy)]
pub struct Updates {
    core: Core,
    ui: Ui,
    /// One is there.
    there: StoredValue<bool>,
    /// It serves this page already (another tab let it): only a new start is missing.
    taken: StoredValue<bool>,
    /// The person asked for it: no better moment is waited for.
    wanted: StoredValue<bool>,
    /// The person looked for it by hand: it is offered as soon as it is there.
    asked: StoredValue<bool>,
    /// What the search by hand says now.
    pub found: RwSignal<Option<Found>>,
    /// The person was told, since the app was last brought to the front.
    told: StoredValue<bool>,
    touched: StoredValue<f64>,
    /// The app started as another version by itself, and nobody was told yet.
    changed: StoredValue<bool>,
}

pub fn watch(core: Core, ui: Ui) {
    let new = StoredValue::new;
    let touched = StoredValue::new(f64::NEG_INFINITY);
    let w = Updates {
        core,
        ui,
        there: new(false),
        taken: new(false),
        wanted: new(false),
        asked: new(false),
        found: RwSignal::new(None),
        told: new(false),
        touched,
        // only what the page before this one left: what this one leaves is for the next
        changed: new(take(CHANGED).is_some()),
    };
    provide_context(w);
    worker::watch(
        move || w.arrived(),
        move || {
            w.taken.set_value(true);
            w.arrived();
        },
        move || w.dropped(),
    );
    Effect::new(move |_| {
        core.running.track();
        w.say_changed();
    });
    // from here on the app decides; before, `index.html` lets a waiting build take over at once
    let _ = js_sys::Reflect::set(&window(), &"fmUpdates".into(), &true.into());
    for event in ["pointerdown", "keydown"] {
        let _ = window_event_listener_untyped(event, move |_| w.touched.set_value(crate::diag::now()));
    }
    let _ = window_event_listener_untyped("visibilitychange", move |_| {
        if !document().hidden() {
            w.told.set_value(false);
            worker::look();
            w.say_changed();
        }
        w.settle();
    });
    set_interval(
        || {
            if !document().hidden() {
                worker::look();
            }
        },
        LOOK,
    );
}

impl Updates {
    fn arrived(self) {
        if !self.there.get_value() {
            self.there.set_value(true);
            fm_diag::count("app.update.arrived", 1);
            set_interval(move || self.settle(), TRY);
        }
        self.settle();
    }

    /// It did not arrive whole. The next look tries again; only who asked for it is told.
    fn dropped(self) {
        if !self.there.get_value() && self.asked.get_value() {
            self.asked.set_value(false);
            self.found.set(Some(Found::Broken));
        }
    }

    /// Look because the person asks: `found` says what came of it, and a version that is there or on its way is offered instead of waiting for a
    /// moment in which nobody notices.
    pub async fn look_now(self) {
        self.found.set(None);
        self.asked.set_value(true);
        self.told.set_value(false);
        match worker::look_now().await {
            Looked::Coming => self.found.set(Some(Found::Loading)),
            Looked::Waiting => self.arrived(),
            // one that serves another tab already is not looked for again
            _ if self.there.get_value() => self.settle(),
            Looked::Newest => self.nothing(Found::Newest),
            Looked::NoAnswer => self.nothing(Found::NoAnswer),
        }
    }

    fn nothing(self, found: Found) {
        self.asked.set_value(false);
        // one that failed while the answer was on its way has said so
        if self.found.with_untracked(Option::is_none) {
            self.found.set(Some(found));
        }
    }

    fn settle(self) {
        // (after a fault the card for it stays until the person answers it: whichever way they take leads to the new version)
        if !self.there.get_value() || crate::has_crashed() {
            return;
        }
        let next = next(self.moment());
        if self.asked.get_value() {
            // whoever asked is only ever kept waiting by something unsaved
            self.found.set(Some(match next {
                Next::Wait if !store::outbox_safe() => Found::Full,
                Next::Wait if unsent() => Found::Reporting,
                Next::Wait => Found::Typing,
                _ => Found::There,
            }));
        }
        match next {
            Next::Switch => self.switch(),
            Next::Offer if !self.told.get_value() && !document().hidden() => {
                self.told.set_value(true);
                let text = if kept_on_device() == Some(false) { words::UPDATE_ENDS_TRYOUT } else { words::UPDATE_THERE };
                let now = move |()| {
                    self.wanted.set_value(true);
                    self.settle();
                };
                self.ui.snack.set(Some(Snack::with(text, words::UPDATE_NOW, move || now(()))));
            }
            Next::Offer | Next::Wait => {}
        }
    }

    fn moment(self) -> Moment {
        let ui = self.ui;
        let marking = ui.working.with_untracked(Option::is_some);
        let out = self.core.peek(|i| i.device.lauf().is_some()).unwrap_or(false);
        Moment {
            unsaved: writing() || unsent() || !store::outbox_safe(),
            wanted: self.wanted.get_value(),
            asked: self.asked.get_value(),
            // (picking a picture for a Meldung puts the app out of sight)
            at_work: marking || begun(self.core, ui) || ui.place.with_untracked(is_reporting) || out || kept_on_device() == Some(false),
            reading: ui.place.with_untracked(Option::is_some)
                || (ui.studio.get_untracked() && ui.form.get_untracked() == Form::Phone)
                || ui.searching.get_untracked()
                || ui.choosing.get_untracked()
                || ui.menu.get_untracked()
                || ui.locate.get_untracked() != Locate::Off
                // a window of the browser's own kind (the QR scanner)
                || document().query_selector("dialog[open]").ok().flatten().is_some()
                // the browser asks something of its own (a passkey), or another window is in front
                || !document().has_focus().unwrap_or(true),
            hidden: document().hidden(),
            untouched_ms: crate::diag::now() - self.touched.get_value(),
        }
    }

    fn switch(self) {
        if let Some(store) = session() {
            let _ = if self.wanted.get_value() { store.remove_item(CHANGED) } else { store.set_item(CHANGED, "1") };
        }
        if let Some(aktion) = self.core.peek(|i| if let Server::Remote(r) = &i.server { Some(r.aktion.clone()) } else { None }).flatten() {
            if let Some(store) = session() {
                let _ = store.set_item(RESUME, &aktion);
            }
        }
        // the new version says when it serves this page (`taken`), then this comes here again through `settle`
        if self.taken.get_value() || !worker::take_over() {
            let _ = window().location().reload();
        }
    }

    /// Says once that the app changed its version by itself, when somebody can see it: on the screen, with an Aktion open.
    fn say_changed(self) {
        if self.changed.get_value() && !document().hidden() && self.core.running.get_untracked() {
            self.changed.set_value(false);
            self.ui.note(t().update_fertig());
        }
    }
}

fn session() -> Option<web_sys::Storage> {
    window().session_storage().ok().flatten()
}

/// What the page before left under this name, once.
fn take(name: &str) -> Option<String> {
    let store = session()?;
    let left = store.get_item(name).ok().flatten()?;
    let _ = store.remove_item(name);
    Some(left)
}

/// The Aktion that was open when the app changed its version, once.
pub fn resumed() -> Option<String> {
    take(RESUME)
}
