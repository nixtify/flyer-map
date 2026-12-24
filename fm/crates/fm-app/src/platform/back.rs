//! The way back of the phone (the gesture, the key, the arrow of the browser) closes what lies over the screen instead of leaving the app.
use leptos::{ev, leptos_dom::helpers::WindowListenerHandle, prelude::*};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::JsValue;

/// One step the way back can take. Dropped before it was taken (closed another way), it is taken out of the history again.
pub struct Step {
    taken: Rc<Cell<bool>>,
    listener: Option<WindowListenerHandle>,
}

impl Step {
    /// `on_back` runs when the person goes back.
    pub fn new(on_back: impl Fn() + 'static) -> Step {
        let taken = Rc::new(Cell::new(false));
        if let Ok(history) = window().history() {
            let _ = history.push_state_with_url(&JsValue::NULL, "", None);
        }
        let gone = taken.clone();
        let listener = window_event_listener(ev::popstate, move |_| {
            if !gone.replace(true) {
                on_back();
            }
        });
        Step { taken, listener: Some(listener) }
    }
}

impl Drop for Step {
    fn drop(&mut self) {
        if let Some(listener) = self.listener.take() {
            listener.remove();
        }
        if !self.taken.get() {
            if let Ok(history) = window().history() {
                let _ = history.back();
            }
        }
    }
}
