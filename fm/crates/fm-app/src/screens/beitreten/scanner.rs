//! The camera over the whole screen, looking for the QR code of an invitation. It is on only while this is shown, and goes off with the app
//! into the background.
use crate::{
    core::scan,
    platform::{
        camera::{Camera, Refused},
        vibration,
    },
    text::t,
    ui::*,
};
use fm_protocol::code_in;
use leptos::{ev, html, portal::Portal, prelude::*, task::spawn_local};
use std::time::Duration;

/// Between two pictures: a few a second are enough to feel immediate, and leave an old phone time to breathe.
const PAUSE: Duration = Duration::from_millis(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Eye {
    Opening,
    Looking,
    /// A code is in view that is no invitation.
    Other,
    Refused(Refused),
    /// The pictures cannot be read here.
    Broken,
}

impl Eye {
    fn says(self) -> Option<String> {
        match self {
            Eye::Opening | Eye::Looking => None,
            Eye::Other => Some(t().beitreten_andrer_code()),
            Eye::Refused(Refused::Denied) => Some(t().beitreten_kamera_gesperrt()),
            Eye::Refused(Refused::Missing) => Some(t().beitreten_kamera_fehlt()),
            Eye::Broken => Some(t().beitreten_kamera_liest_nicht()),
        }
    }

    fn failed(self) -> bool {
        matches!(self, Eye::Refused(_) | Eye::Broken)
    }
}

/// One look, and the next one after a pause, until a code is found or the scanner is gone (then `camera` is empty).
fn look(camera: StoredValue<Option<Camera>, LocalStorage>, eye: RwSignal<Eye>, on_code: Callback<String>) {
    spawn_local(async move {
        let picture = camera.try_with_value(|c| c.as_ref().and_then(Camera::picture)).flatten();
        if let Some((rgba, width)) = picture {
            let Ok(texts) = scan::codes(rgba, width).await else {
                camera.try_set_value(None);
                eye.try_set(Eye::Broken);
                return;
            };
            if let Some(code) = texts.iter().find_map(|text| code_in(text)) {
                // closed while the thread was reading: nobody wants the code any more
                if camera.try_with_value(Option::is_some) == Some(true) {
                    camera.set_value(None);
                    vibration::tick();
                    on_code.run(code);
                }
                return;
            }
            let now = if texts.is_empty() { Eye::Looking } else { Eye::Other };
            if eye.try_get_untracked().is_some_and(|before| before != now) {
                eye.set(now);
            }
        }
        if camera.try_with_value(Option::is_some) == Some(true) {
            set_timeout(move || look(camera, eye, on_code), PAUSE);
        }
    });
}

#[component]
pub fn Scanner(#[prop(into)] on_code: Callback<String>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let video = NodeRef::<html::Video>::new();
    let close = NodeRef::<html::Div>::new();
    let eye = RwSignal::new(Eye::Opening);
    let camera = StoredValue::new_local(None::<Camera>);
    Effect::new(move |_| {
        let Some(element) = video.get() else { return };
        spawn_local(async move {
            match Camera::open(element).await {
                // closed while the person was asked: the value is gone, and dropping the camera switches it off
                Ok(on) => {
                    if camera.try_set_value(Some(on)).is_none() {
                        eye.set(Eye::Looking);
                        look(camera, eye, on_code);
                    }
                }
                Err(why) => {
                    eye.try_set(Eye::Refused(why));
                }
            }
        });
    });
    Effect::new(move |_| {
        if let Some(button) = close.get().and_then(|c| c.query_selector("button").ok().flatten()) {
            let _ = wasm_bindgen::JsCast::unchecked_into::<web_sys::HtmlElement>(button).focus();
        }
    });
    let hidden = window_event_listener_untyped("visibilitychange", move |_| {
        if document().hidden() {
            on_close.run(());
        }
    });
    let keys = window_event_listener(ev::keydown, move |e| {
        if e.key() == "Escape" {
            on_close.run(());
        }
    });
    on_cleanup(move || {
        hidden.remove();
        keys.remove();
    });
    view! {
        <Portal>
            <div class="scanner" role="dialog" aria-modal="true" aria-label=t().beitreten_scannen()>
                <video node_ref=video class:on=move || matches!(eye.get(), Eye::Looking | Eye::Other) autoplay playsinline prop:muted=true aria-hidden="true"></video>
                <Show when=move || !eye.get().failed()>
                    <div class="scanner-frame" aria-hidden="true"></div>
                </Show>
                <Show when=move || eye.get() == Eye::Opening>
                    <div class="scanner-wait"><Loading /></div>
                </Show>
                <p class="scanner-says" class:failed=move || eye.get().failed() role="status">{move || eye.get().says()}</p>
                <div class="scanner-foot" node_ref=close>
                    <IconButton icon=IconName::Close label=t().allgemein_schliessen() size=Size::M tone=Tone::Tonal on_click=on_close />
                </div>
            </div>
        </Portal>
    }
}
