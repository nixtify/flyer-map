//! The camera over the whole screen, looking for the QR code of an invitation. It is on only while this is shown, and goes off with the app
//! into the background.
use crate::{
    core::scan,
    platform::{
        back::closes,
        camera::{Camera, Refused},
        vibration,
    },
    text::t,
    ui::*,
};
use fm_protocol::code_in;
use leptos::{html, prelude::*, task::spawn_local};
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
        if camera.try_with_value(|c| c.as_ref().is_some_and(Camera::lost)) == Some(true) {
            camera.set_value(None);
            eye.set(Eye::Refused(Refused::Missing));
            return;
        }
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

/// `on_code`: an invitation was in view. `on_type`: the person would rather type it. `on_close` follows on both, and on every other way out.
#[component]
pub fn Scanner(#[prop(into)] on_code: Callback<String>, #[prop(into)] on_type: Callback<()>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    let video = NodeRef::<html::Video>::new();
    let eye = RwSignal::new(Eye::Opening);
    let camera = StoredValue::new_local(None::<Camera>);
    // a dialog of the browser: what lies behind it can be neither tapped nor reached, and closing it gives the focus back
    let open = RwSignal::new(true);
    let close = move || {
        camera.try_set_value(None);
        open.try_set(false);
        if let Some(window) = dialog.get_untracked() {
            window.close();
        }
    };
    let found = Callback::new(move |code| {
        on_code.run(code);
        close();
    });
    Effect::new(move |_| {
        if let Some(window) = dialog.get() {
            let _ = window.show_modal();
        }
    });
    Effect::new(move |_| {
        let Some(element) = video.get() else { return };
        spawn_local(async move {
            match Camera::open(element).await {
                // closed while the person was asked: the value is gone, and dropping the camera switches it off
                Ok(on) => {
                    if camera.try_set_value(Some(on)).is_none() {
                        eye.set(Eye::Looking);
                        look(camera, eye, found);
                    }
                }
                Err(why) => {
                    eye.try_set(Eye::Refused(why));
                }
            }
        });
    });
    closes(Signal::derive(move || usize::from(open.get())), close);
    let hidden = window_event_listener_untyped("visibilitychange", move |_| {
        if document().hidden() {
            close();
        }
    });
    on_cleanup(move || hidden.remove());
    view! {
        <dialog class="scanner" node_ref=dialog aria-label=t().beitreten_scannen() on:close=move |_| on_close.run(())>
            <video node_ref=video class:on=move || matches!(eye.get(), Eye::Looking | Eye::Other) autoplay playsinline prop:muted=true aria-hidden="true"></video>
            <Show when=move || !eye.get().failed()>
                <div class="scanner-frame" aria-hidden="true"></div>
            </Show>
            <Show when=move || eye.get() == Eye::Opening>
                <div class="scanner-wait"><Loading /></div>
            </Show>
            <div class="scanner-says" class:failed=move || eye.get().failed()>
                <p role="status">{move || eye.get().says()}</p>
                <Show when=move || eye.get().failed()>
                    <Button
                        label=t().beitreten_eintippen()
                        tone=Tone::Filled
                        on_click=move |()| {
                            close();
                            on_type.run(());
                        }
                    />
                </Show>
            </div>
            <div class="scanner-foot">
                <IconButton icon=IconName::Close label=t().allgemein_schliessen() size=Size::M tone=Tone::Tonal on_click=move |()| close() />
            </div>
        </dialog>
    }
}
