//! The words of the app. They live in `i18n/<language>/<screen>.ftl` (Fluent, docs/MANIFEST-TECHNIK.md §4); `build.rs` makes a function of
//! each, so `karte-naeher` is `t().karte_naeher()`. A text that is missing or called with the wrong arguments does not get built; one that nobody
//! uses is a warning, which `scripts/rs-check.sh` does not let pass.
#[cfg(test)]
mod fixed;
#[cfg(test)]
mod labels;

// (made by a program; Clippy would write one `impl` of it shorter)
#[allow(clippy::derivable_impls)]
mod made {
    include!(concat!(env!("OUT_DIR"), "/texts.rs"));
}

use leptos::prelude::*;
pub use made::L10n;
use made::L10nLanguage;
use std::cell::{Cell, RefCell};

/// Where the choice is kept on the device.
const KEY: &str = "fm-language";

thread_local! {
    static NOW: Cell<Option<&'static L10nLanguage>> = const { Cell::new(None) };
    /// The words of every language used so far: each is loaded once and stays for as long as the page does.
    static LOADED: RefCell<Vec<(L10n, &'static L10nLanguage)>> = const { RefCell::new(Vec::new()) };
    static LANGUAGE: ArcRwSignal<L10n> = ArcRwSignal::new(L10n::default());
}

/// The words in the language in use (German unless `start` said otherwise).
pub fn t() -> &'static L10nLanguage {
    NOW.get().unwrap_or_else(|| speak(L10n::default()))
}

/// The language in use. Words are read when a screen is made, so whoever follows this makes the screens anew (`lib.rs`).
pub fn language() -> L10n {
    LANGUAGE.with(|l| l.get())
}

/// Begin with the language chosen on this device, unless the address asks for one (`?sprache=en`: for looking at a screen).
pub fn start() {
    let search = window().location().search().unwrap_or_default();
    let asked = web_sys::UrlSearchParams::new_with_str(&search).ok().and_then(|p| p.get("sprache"));
    // one that there is none of does not stand in the way of the chosen one
    let known = |l: Option<String>| l.and_then(|l| l.parse().ok());
    if let Some(language) = known(asked).or_else(|| known(crate::platform::kept(KEY))) {
        put(language);
    }
}

/// The person chose a language: kept on the device, and every screen is made anew in it.
pub fn choose(language: L10n) {
    crate::platform::keep(KEY, &language);
    put(language);
}

fn put(language: L10n) {
    speak(language);
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("lang", &language);
    }
    LANGUAGE.with(|l| l.set(language));
}

fn speak(language: L10n) -> &'static L10nLanguage {
    let words = LOADED.with_borrow_mut(|loaded| match loaded.iter().find(|(l, _)| *l == language) {
        Some((_, words)) => *words,
        None => {
            let words: &'static L10nLanguage = Box::leak(Box::new(language.load()));
            loaded.push((language, words));
            words
        }
    });
    NOW.set(Some(words));
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::words;

    #[test]
    fn numbers_choose_their_words_in_each_language() {
        assert_eq!(t().allgemein_haeuser(1), "1 Haus");
        assert_eq!(t().allgemein_haeuser(0), "0 Häuser");
        assert_eq!(t().allgemein_personen(1), "1 Person");
        let en = speak(L10n::En);
        assert_eq!((en.allgemein_haeuser(1), en.allgemein_haeuser(12)), ("1 house".into(), "12 houses".into()));
        assert_eq!(t().navigation_lauf_in("Nordstadt"), "Run in Nordstadt", "the language stays once chosen");
        assert!(std::ptr::eq(speak(L10n::En), en), "a language is loaded once");
        assert_eq!((words::metres(12_440.0), words::ground(1_824_000.0)), ("12.4 km".into(), "1.82 km²".into()), "a comma would be thousands");
        // the thread may run another test after this one
        speak(L10n::De);
    }
}
