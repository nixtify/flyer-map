//! Joining in the app of the device: on a phone a link opens in the browser, which knows nothing of the app on the home screen (on an iPhone the
//! two share no sign-in and nothing opens the app). So the code goes over by hand: shown large, copied with one tap, pasted there.
use crate::{
    platform::{
        copy,
        install::{installed, Device},
    },
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// Might the person have the app beside this page? Then both ways are offered.
pub fn beside_the_app() -> bool {
    Device::this() != Device::Computer && !installed()
}

/// The code to take along, and the way back to joining here.
#[component]
pub fn InTheApp(code: String, #[prop(into)] on_here: Callback<()>) -> impl IntoView {
    // what became of the last tap: copied, or not allowed
    let copied = RwSignal::new(None::<bool>);
    let text = code.clone();
    let label = Signal::derive(move || if copied.get() == Some(true) { t().einladen_code_kopiert() } else { t().einladen_code_kopieren() });
    let icon = move || if copied.get() == Some(true) { IconName::Check } else { IconName::Clipboard };
    view! {
        <p class="body">{t().beitreten_app_weg()}</p>
        <p class="join-code code-text">{code}</p>
        <Show when=move || copied.get() == Some(false)>
            <p class="body muted" role="status">{t().einladen_code_bleibt()}</p>
        </Show>
        {move || {
            let text = text.clone();
            let take = move |()| {
                copy(text.clone(), move |ok| {
                    copied.try_set(Some(ok));
                })
            };
            view! { <Button label=label tone=Tone::Filled block=true icon=icon() on_click=take /> }
        }}
        <Button label=t().beitreten_hier() tone=Tone::Text block=true on_click=on_here />
    }
}
