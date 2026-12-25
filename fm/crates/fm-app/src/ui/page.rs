//! The frame of a place (style/24-page.css): on a phone a [`Page`] over the whole screen with one button at the bottom start, the way back,
//! and at the bottom end the [`Acts`], what can be done here. `Acts` may stand anywhere in the content: they always sit in the corner of the
//! page, sheet or panel around them, and the content scrolls under them.
use super::icon::{Icon, IconName};
use crate::text::t;
use leptos::prelude::*;

/// More than this do not fit beside each other under a thumb; the rest belongs into the content.
const MOST: usize = 3;

/// One thing that can be done here.
#[derive(Clone)]
pub struct Act {
    icon: IconName,
    label: String,
    words: Option<String>,
    danger: bool,
    disabled: Signal<bool>,
    run: Callback<()>,
}

impl Act {
    pub fn new(icon: IconName, label: impl Into<String>, run: impl Fn() + Send + Sync + 'static) -> Act {
        Act { icon, label: label.into(), words: None, danger: false, disabled: Signal::stored(false), run: Callback::new(move |()| run()) }
    }

    /// A word beside the symbol, where the symbol alone does not say it (the main one only).
    pub fn words(mut self, words: impl Into<String>) -> Act {
        self.words = Some(words.into());
        self
    }

    /// Deletes or ends something: red and never filled, also where it is the only thing left to do.
    pub fn danger(mut self) -> Act {
        self.danger = true;
        self
    }

    pub fn disabled(mut self, when: impl Into<Signal<bool>>) -> Act {
        self.disabled = when.into();
        self
    }

    fn class(&self, main: bool) -> &'static str {
        match (main, self.danger) {
            (_, true) => "act state danger",
            (true, _) => "act state main",
            _ => "act state",
        }
    }
}

/// What can be done here: up to three symbols in one group, the last one filled, the main one (never a red one). Leave out what the person may not do.
#[component]
pub fn Acts(#[prop(into)] acts: Signal<Vec<Act>>) -> impl IntoView {
    let buttons = move || {
        let acts = acts.get();
        debug_assert!(acts.len() <= MOST, "{} actions, at most {MOST} stand in the corner", acts.len());
        let last = acts.len().saturating_sub(1);
        let button = |(n, act): (usize, Act)| {
            let (class, disabled, run) = (act.class(n == last), act.disabled, act.run);
            view! {
                <button type="button" class=class aria-label=act.label.clone() title=act.label disabled=move || disabled.get() on:click=move |_| run.run(())>
                    <Icon name=act.icon />
                    {act.words.map(|w| view! { <span aria-hidden="true">{w}</span> })}
                </button>
            }
        };
        (!acts.is_empty()).then(
            || view! { <div class="acts" role="group" aria-label=t().allgemein_aktionen()>{acts.into_iter().enumerate().map(button).collect_view()}</div> },
        )
    };
    view! { {buttons} }
}

/// A place over the whole screen: its title, its content, and the way back under the thumb.
#[component]
pub fn Page(#[prop(into)] title: Signal<String>, #[prop(into)] on_back: Callback<()>, children: Children) -> impl IntoView {
    // the keyboard and a screen reader go on here, not on what lies under it
    let page = NodeRef::<leptos::html::Section>::new();
    page.on_load(crate::platform::focus::focus_on);
    view! {
        <section node_ref=page class="page" tabindex="-1" aria-label=move || title.get()>
            <div class="page-scroll">
                <h2 class="page-title">{move || title.get()}</h2>
                {children()}
            </div>
            <button type="button" class="page-back state" aria-label=t().allgemein_zurueck() title=t().allgemein_zurueck() on:click=move |_| on_back.run(())>
                <Icon name=IconName::Back />
            </button>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::{Act, IconName};

    #[test]
    fn the_main_one_is_never_the_red_one() {
        let act = Act::new(IconName::Trash, "Löschen", || {}).danger();
        assert_eq!(act.class(false), "act state danger");
        assert_eq!(act.class(true), "act state danger", "all that is left to do is still no invitation to do it");
    }
}
