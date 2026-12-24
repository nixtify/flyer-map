//! The short vibration of the device: whether it has one, whether the person wants it, and the one place that asks for it. Safari on iPhone
//! and iPad has none: there `navigator.vibrate` is missing, and calling it throws through the Rust that called, whose rest never runs.
use super::{keep, kept};
use std::cell::Cell;

const KEY: &str = "fm-vibrate";

thread_local! {
    static WANTED: Cell<bool> = Cell::new(kept(KEY).as_deref() != Some("off"));
}

/// Does this device vibrate at all?
pub fn there() -> bool {
    js_sys::Reflect::has(&leptos::prelude::window().navigator(), &"vibrate".into()).unwrap_or(false)
}

pub fn wanted() -> bool {
    WANTED.get()
}

/// Vibration on or off, kept on this device.
pub fn set_wanted(on: bool) {
    WANTED.set(on);
    keep(KEY, if on { "on" } else { "off" });
}

/// Vibrate for so many ms, pause, vibrate, …: only where the device can and the person wants it.
pub fn buzz(pattern: &[u32]) {
    if wanted() && there() {
        let pattern: js_sys::Array = pattern.iter().map(|ms| wasm_bindgen::JsValue::from(*ms)).collect();
        let _ = leptos::prelude::window().navigator().vibrate_with_pattern(&pattern);
    }
}

/// The faintest buzz: a finger slid onto another choice (a detent, felt rather than heard).
pub fn tick() {
    buzz(&[4]);
}
