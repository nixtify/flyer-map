//! New versions of the app: looked for at the start, on coming back to it and every ten minutes, loaded in the background, and taken when
//! it interrupts nobody (`model/update.rs`). Edits lie in the outbox on the device before and after; the Aktion that was open opens again.
use super::state::{Form, Locate, Ui};
use crate::{
    core::{kept_on_device, store, Core, Server},
    model::{
        update::{next, Moment, Next},
        words,
    },
    platform::worker::{self, Looked},
    ui::Snack,
};
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen::JsCast;

const LOOK: Duration = Duration::from_secs(600);
/// While one waits: is this a good moment?
const TRY: Duration = Duration::from_secs(5);
/// The Aktion to open again after the change (`sessionStorage`: only this tab, only once).
const RESUME: &str = "fm-resume";

/// What came of looking for a newer version by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Newest,
    Loading,
    /// It is there and offered.
    There,
    /// It is there, but words that somebody typed would be lost.
    Typing,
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
    // from here on the app decides; before, `index.html` lets a waiting build take over at once
    let _ = js_sys::Reflect::set(&window(), &"fmUpdates".into(), &true.into());
    for event in ["pointerdown", "keydown"] {
        let _ = window_event_listener_untyped(event, move |_| w.touched.set_value(crate::diag::now()));
    }
    let _ = window_event_listener_untyped("visibilitychange", move |_| {
        if !document().hidden() {
            w.told.set_value(false);
            worker::look();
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
        if !self.there.get_value() {
            return;
        }
        let next = next(self.moment());
        if self.asked.get_value() {
            // whoever asked is only ever kept waiting by something unsaved
            self.found.set(Some(match next {
                Next::Wait if store::outbox_safe() => Found::Typing,
                Next::Wait => Found::Full,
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
                self.ui.snack.set(Some(Snack { text: text.into(), action: Some((words::UPDATE_NOW.into(), Callback::new(now))) }));
            }
            Next::Offer | Next::Wait => {}
        }
    }

    fn moment(self) -> Moment {
        let ui = self.ui;
        let marking = ui.working.with_untracked(Option::is_some) || ui.walk.with_untracked(|w| !w.is_empty());
        let drawing = ui.drawing.with_untracked(Option::is_some) || ui.reshaping.with_untracked(Option::is_some);
        let out = self.core.peek(|i| i.device.lauf().is_some()).unwrap_or(false);
        let making = self.core.making.with_untracked(|m| m.values().any(|x| !x.failed()));
        Moment {
            unsaved: writing() || !store::outbox_safe(),
            wanted: self.wanted.get_value(),
            asked: self.asked.get_value(),
            at_work: marking || drawing || out || making || kept_on_device() == Some(false),
            reading: ui.place.with_untracked(Option::is_some)
                || (ui.studio.get_untracked() && ui.form.get_untracked() == Form::Phone)
                || ui.searching.get_untracked()
                || ui.choosing.get_untracked()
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
        if let Some(aktion) = self.core.peek(|i| if let Server::Remote(r) = &i.server { Some(r.aktion.clone()) } else { None }).flatten() {
            if let Ok(Some(store)) = window().session_storage() {
                let _ = store.set_item(RESUME, &aktion);
            }
        }
        // the new version says when it serves this page (`taken`), then this comes here again through `settle`
        if self.taken.get_value() || !worker::take_over() {
            let _ = window().location().reload();
        }
    }
}

/// Something typed that a new start would lose: a field in use or filled, or an open dialog. A colour always has a value, and what stands in a
/// closed dialog was let go.
fn writing() -> bool {
    let found = |css: &str| document().query_selector(css).ok().flatten().is_some();
    found("input:focus, textarea:focus, .dialog.open") || {
        let fields = document().query_selector_all("input:not([type=checkbox], [type=radio], [type=range], [type=color]), textarea").ok();
        fields.is_some_and(|all| {
            (0..all.length())
                .filter_map(|i| all.get(i))
                .filter(|n| n.dyn_ref::<web_sys::Element>().is_some_and(|e| matches!(e.closest(".dialog:not(.open)"), Ok(None))))
                .any(|n| js_sys::Reflect::get(&n, &"value".into()).ok().and_then(|v| v.as_string()).is_some_and(|v| !v.trim().is_empty()))
        })
    }
}

/// The Aktion that was open when the app changed its version, once.
pub fn resumed() -> Option<String> {
    let store = window().session_storage().ok().flatten()?;
    let aktion = store.get_item(RESUME).ok().flatten()?;
    let _ = store.remove_item(RESUME);
    Some(aktion)
}
