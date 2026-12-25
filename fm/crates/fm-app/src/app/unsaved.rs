//! What the person has begun and nobody else knows yet: lost when the app starts anew or goes somewhere else on its own. Asked in one place, by
//! a new version of the app (`update.rs`) and by an invitation that leads elsewhere (`arrive.rs`).
use super::state::Ui;
use crate::core::Core;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// A drawing, a new outline, a line under the finger or a Strecke not set yet, or a Gebiet whose map is being made.
pub fn begun(core: Core, ui: Ui) -> bool {
    core.making.with_untracked(|m| m.values().any(|x| !x.failed()))
        || !ui.stroke.with_untracked(Vec::is_empty)
        || ui.drawing.with_untracked(Option::is_some)
        || ui.reshaping.with_untracked(Option::is_some)
        || ui.walk.with_untracked(|w| !w.is_empty())
}

/// Would going elsewhere now lose something?
pub fn any(core: Core, ui: Ui) -> bool {
    begun(core, ui) || typed()
}

/// A field in use, or something typed: while a keyboard is up nothing starts anew.
pub fn writing() -> bool {
    document().query_selector("input:focus, textarea:focus").ok().flatten().is_some() || typed()
}

/// An open dialog, or a filled field.
fn typed() -> bool {
    if document().query_selector(".dialog.open").ok().flatten().is_some() {
        return true;
    }
    // (a colour always has a value)
    let words = "input:not([type=checkbox]):not([type=radio]):not([type=range]):not([type=color]), textarea";
    let Ok(fields) = document().query_selector_all(words) else { return false };
    (0..fields.length()).filter_map(|i| fields.get(i)?.dyn_into::<web_sys::Element>().ok()).any(|field| {
        // closed dialogs stay in the page, inert
        let shown = field.closest("[inert]").ok().flatten().is_none();
        let value = js_sys::Reflect::get(&field, &"value".into()).ok().and_then(|v| v.as_string());
        shown && value.is_some_and(|v| !v.trim().is_empty())
    })
}
