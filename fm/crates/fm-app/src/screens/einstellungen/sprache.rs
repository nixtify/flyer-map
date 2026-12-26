//! The language of the app, kept on the device. A language is called by its own name in every language.
use crate::{
    text::{self, t, L10n},
    ui::*,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// Where the choice stands on the page.
const ID: &str = "sprache";

/// Every screen is made anew in the other language, this one too: the person stays at the choice they just made.
fn choose(language: L10n) {
    text::choose(language);
    // a frame later than the new page, which starts at its top and takes the focus (`platform::focus::arrive`)
    request_animation_frame(|| {
        request_animation_frame(|| {
            let chosen = document().query_selector(&format!("#{ID} [aria-checked=true]")).ok().flatten();
            if let Some(button) = chosen.and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok()) {
                let _ = button.focus();
            }
        });
    });
}

#[component]
pub fn Sprache() -> impl IntoView {
    let t = t();
    let languages = vec![(L10n::De, t.einstellungen_deutsch(), None), (L10n::En, t.einstellungen_englisch(), None)];
    view! {
        <Block heading=t.einstellungen_sprache()>
            <div id=ID>
                <Choice label=t.einstellungen_sprache() tonal=true options=languages value=Signal::derive(text::language) on_change=choose />
            </div>
        </Block>
    }
}
