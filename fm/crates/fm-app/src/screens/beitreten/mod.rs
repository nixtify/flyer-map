//! Joining with an invitation: its code scanned from a QR code, typed, or brought along by a link.
mod app;
pub mod einladen;
pub mod lauf;
mod scanner;
pub mod teilen;

use crate::{
    app::{arrive, state::Ui},
    core::{scan, Core},
    platform::focus::focus_on,
    text::t,
    ui::*,
};
use app::{beside_the_app, InTheApp};
use fm_protocol::{code_in, display_code};
use leptos::{html, prelude::*, task::spawn_local};
use scanner::Scanner;
use wasm_bindgen::JsCast;

/// The card of the first screen. `known`: somebody is signed in on this device, so the others know them already. `refused`: why the code was not
/// taken before. `on_joined`: it was, but leads into no single Aktion. `inside`: a page of the open app, which says what it is.
#[component]
pub fn Join(
    core: Core,
    ui: Ui,
    #[prop(optional, into)] code: String,
    #[prop(optional_no_strip)] refused: Option<String>,
    #[prop(optional)] known: bool,
    #[prop(optional)] inside: bool,
    #[prop(optional, into)] on_joined: Option<Callback<()>>,
) -> impl IntoView {
    let read = |text: &str| code_in(text).map_or_else(|| text.trim_start().to_uppercase(), |code| display_code(&code));
    let (code, name, error, busy) = (RwSignal::new(read(&code)), RwSignal::new(String::new()), RwSignal::new(refused), RwSignal::new(false));
    let scanning = RwSignal::new(false);
    // by a link, on a phone: they may have the app already, which the link did not find
    let (both_ways, in_app) = (!known && !code.with_untracked(String::is_empty) && beside_the_app(), RwSignal::new(false));
    let card = NodeRef::<html::Section>::new();
    // the button that was tapped goes with its way: the keyboard and a screen reader go on in the card
    let show_app = move |on: bool| {
        in_app.set(on);
        if let Some(card) = card.get_untracked() {
            focus_on(card);
        }
    };
    let valid = Memo::new(move |_| code.with(|c| code_in(c).is_some()));
    let ready = Signal::derive(move || valid.get() && (known || name.with(|n| !n.trim().is_empty())));
    let take = move |text: String| {
        error.set(None);
        code.set(read(&text));
    };
    let go = move |()| {
        if !ready.get_untracked() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            let (code, name) = (code.get_untracked(), name.get_untracked());
            let redeemed = if inside { arrive::redeem_inside(ui, &code).await.map(|()| true) } else { arrive::redeem(core, ui, &code, name.trim()).await };
            match redeemed {
                // (into its Aktion: this screen is gone)
                Ok(true) => {}
                Ok(false) => {
                    if let Some(on_joined) = on_joined {
                        on_joined.try_run(());
                    }
                }
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    let here = move || {
        view! {
            <TextField
                label=t().beitreten_code()
                value=code
                on_input=take
                code=true
                placeholder=t().beitreten_code_muster()
                on_enter=go
                bad=Signal::derive(move || error.with(Option::is_some))
                help=Signal::derive(move || error.get().unwrap_or_default())
            />
            <Show when=move || valid.get() && !known>
                <TextField label=t().beitreten_dein_name() value=name on_input=move |v| name.set(v) icon=IconName::Users max=60u32 on_enter=go />
            </Show>
            <div class="join-actions" data-row="">
                {scan::available().then(|| view! { <Button label=t().beitreten_scannen() tone=Tone::Tonal icon=IconName::Qr on_click=move |()| scanning.set(true) /> })}
                <Button label=t().beitreten_los() tone=Tone::Filled busy=busy disabled=Signal::derive(move || !ready.get()) on_click=go />
            </div>
            <Show when=move || both_ways && valid.get()>
                <Button label=t().beitreten_habe_app() tone=Tone::Text block=true icon=IconName::AddHome on_click=move |()| show_app(true) />
            </Show>
        }
    };
    view! {
        <section class="join-card" class:start-card=!inside tabindex="-1" node_ref=card aria-label=t().beitreten_titel()>
            {(!inside).then(|| view! { <h2 class="title-l">{t().beitreten_titel()}</h2> })}
            <Show when=move || in_app.get() fallback=here>
                <InTheApp code=code.get_untracked() on_here=move |()| show_app(false) />
            </Show>
            <Show when=move || scanning.get()>
                <Scanner
                    on_code=take
                    on_type=move |()| {
                        // the code is the first field of the card
                        if let Some(field) = card.get_untracked().and_then(|c| c.query_selector("input").ok().flatten()) {
                            let _ = field.unchecked_into::<web_sys::HtmlElement>().focus();
                        }
                    }
                    on_close=move |()| scanning.set(false)
                />
            </Show>
        </section>
    }
}

/// Joining from inside the app: with a code or its QR code, by who is signed in.
#[component]
pub fn JoinPage(core: Core, ui: Ui) -> impl IntoView {
    view! {
        <div class="stack">
            <Join core=core ui=ui known=true inside=true />
        </div>
    }
}

/// Can somebody join from here? Not in the try-out, which has no server.
pub fn can_join(core: Core) -> bool {
    core.peek_remote(|_| ()).is_some()
}
