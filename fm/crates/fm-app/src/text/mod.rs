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

use made::{L10n, L10nLanguage};
use std::cell::Cell;

thread_local! {
    static NOW: Cell<Option<&'static L10nLanguage>> = const { Cell::new(None) };
}

/// The words in the language in use (German unless `start` said otherwise).
pub fn t() -> &'static L10nLanguage {
    NOW.get().unwrap_or_else(|| speak(L10n::default()))
}

/// Take the language of the address: `?sprache=en`, for looking at a screen in English. The choice for everybody comes into the settings
/// once every screen has its words here (docs/FEATURES.md, R).
pub fn start() {
    let search = leptos::prelude::window().location().search().unwrap_or_default();
    let asked = web_sys::UrlSearchParams::new_with_str(&search).ok().and_then(|p| p.get("sprache"));
    let Some(language) = asked.and_then(|l| l.parse::<L10n>().ok()) else { return };
    speak(language);
    if let Some(root) = leptos::prelude::document().document_element() {
        let _ = root.set_attribute("lang", &language);
    }
}

/// One language is loaded once and stays for as long as the page does.
fn speak(language: L10n) -> &'static L10nLanguage {
    let words: &'static L10nLanguage = Box::leak(Box::new(language.load()));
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
        assert_eq!((words::metres(12_440.0), words::ground(1_824_000.0)), ("12.4 km".into(), "1.82 km²".into()), "a comma would be thousands");
        // the thread may run another test after this one
        speak(L10n::De);
    }
}
