//! The way back of the phone (the gesture, the key, the arrow of the browser) closes what lies over the screen instead of leaving the app.
use leptos::{ev, leptos_dom::helpers::WindowListenerHandle, prelude::*};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{prelude::Closure, JsCast, JsValue};

thread_local! {
    /// A step is being taken out of the history: the browser does that a moment later and says so with an event nobody asked for.
    static LEAVING: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// The step before it is still on its way out of the history.
    Waiting,
    Set,
    Taken,
}

/// One step that the way back can take. Dropped before it was taken (closed another way), it is taken out of the history again.
pub struct Step {
    state: Rc<Cell<State>>,
    listener: Option<WindowListenerHandle>,
}

fn push() {
    if let Ok(history) = window().history() {
        let _ = history.push_state_with_url(&JsValue::NULL, "", None);
    }
}

impl Step {
    /// `on_back` runs when the person goes back.
    pub fn new(on_back: impl Fn() + 'static) -> Step {
        let state = Rc::new(Cell::new(if LEAVING.get() { State::Waiting } else { State::Set }));
        if state.get() == State::Set {
            push();
        }
        let now = state.clone();
        let listener = window_event_listener(ev::popstate, move |_| match now.get() {
            State::Waiting => {
                push();
                now.set(State::Set);
            }
            State::Set => {
                now.set(State::Taken);
                on_back();
            }
            State::Taken => {}
        });
        Step { state, listener: Some(listener) }
    }
}

impl Drop for Step {
    fn drop(&mut self) {
        if let Some(listener) = self.listener.take() {
            listener.remove();
        }
        if self.state.get() != State::Set {
            return;
        }
        let Ok(history) = window().history() else { return };
        LEAVING.set(true);
        let gone = Closure::once_into_js(|| LEAVING.set(false));
        let once = web_sys::AddEventListenerOptions::new();
        once.set_once(true);
        let _ = window().add_event_listener_with_callback_and_add_event_listener_options("popstate", gone.unchecked_ref(), &once);
        let _ = history.back();
    }
}
