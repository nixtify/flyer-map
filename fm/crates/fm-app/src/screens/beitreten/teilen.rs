//! Handing an invitation on: its link by the share sheet or the clipboard, or its code alone.
use crate::{
    app::state::Ui,
    platform::{copy, join_link, share, Handed},
    text::t,
    ui::Snack,
};
use fm_protocol::{display_code, Invite};
use leptos::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The share sheet of the phone (where there is none, the clipboard).
    Share,
    Copy,
}

/// Hand the link of an invitation on.
pub fn hand_on(ui: Ui, invite: &Invite, way: Way) {
    pass(ui, join_link(&display_code(&invite.code)), t().einladen_betreff(), way);
}

/// Hand the link into a Lauf on.
pub fn hand_on_lauf(ui: Ui, invite: &Invite, gebiet: &str) {
    pass(ui, join_link(&display_code(&invite.code)), t().einladen_betreff_lauf(gebiet), Way::Share);
}

fn pass(ui: Ui, url: String, title: String, way: Way) {
    let (u, s) = (url.clone(), title.clone());
    let done = move |how| match how {
        Handed::Shared | Handed::Cancelled => {}
        Handed::Copied => ui.note(t().einladen_link_kopiert()),
        // too long after the tap (the link had to be made first): a fresh tap does it
        Handed::Refused => {
            let words = if way == Way::Share { t().einladen_teilen() } else { t().einladen_link_kopieren() };
            let again = Callback::new(move |()| pass(ui, u.clone(), s.clone(), way));
            ui.snack.set(Some(Snack { text: t().einladen_link_bereit(), action: Some((words, again)) }));
        }
    };
    match way {
        Way::Share => share(url, title, done),
        Way::Copy => copy(url, move |ok| done(if ok { Handed::Copied } else { Handed::Refused })),
    }
}

fn copy_code(ui: Ui, code: String) {
    copy(code, move |ok| if ok { ui.note(t().einladen_code_kopiert()) } else { ui.say(t().einladen_code_bleibt()) });
}

/// The short code of a link under its QR code; a tap copies it.
#[component]
pub fn ShortCode(ui: Ui, code: String) -> impl IntoView {
    let copied = code.clone();
    view! {
        <button type="button" class="invite-code code-text state" aria-label=format!("{}: {code}", t().einladen_code_kopieren()) on:click=move |_| copy_code(ui, copied.clone())>{code.clone()}</button>
    }
}
