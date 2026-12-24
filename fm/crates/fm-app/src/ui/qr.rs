//! A text as a QR code (style/24-qr.css). Dark on white in every colour scheme: many readers do not take it the other way round.
use leptos::prelude::*;

#[component]
pub fn QrCode(
    #[prop(into)] text: String,
    /// What it is, for assistive technology.
    #[prop(into)]
    label: String,
) -> impl IntoView {
    // a text too long for a code (over 2 000 characters) shows none
    fm_qr::draw(&text).map(|code| {
        let side = code.side();
        view! {
            <svg class="qr" viewBox=format!("0 0 {side} {side}") role="img" aria-label=label shape-rendering="crispEdges">
                <path d=code.path() />
            </svg>
        }
    })
}
