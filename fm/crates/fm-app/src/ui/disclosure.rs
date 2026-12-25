//! A line that folds out what belongs to it (style/24-disclosure.css): a question and its answer. The browser's own `details`, so keyboard,
//! assistive technology and the search in the page work without us.
use super::icon::{Icon, IconName};
use leptos::prelude::*;

/// Several of them stand in a [`Disclosures`].
#[component]
pub fn Disclosure(
    /// The line that is always there.
    #[prop(into)]
    title: String,
    /// Folded out from the start.
    #[prop(optional)]
    open: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <details class="disclosure" open=open>
            <summary class="disclosure-line state">
                <span class="grow">{title}</span>
                <Icon name=IconName::Chevron />
            </summary>
            <div class="disclosure-body body">{children()}</div>
        </details>
    }
}

/// A stack of them that belong together, in the shape of a list.
#[component]
pub fn Disclosures(#[prop(optional, into)] heading: Option<String>, children: Children) -> impl IntoView {
    view! {
        <section>
            {heading.map(|h| view! { <h3 class="list-heading">{h}</h3> })}
            <div class="disclosures">{children()}</div>
        </section>
    }
}
