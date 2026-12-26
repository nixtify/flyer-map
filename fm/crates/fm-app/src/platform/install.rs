//! The app as an app of the device: what kind of device this is, whether it runs installed already, and the browser's own offer to install it
//! (Chrome and Edge; Safari and Firefox have none). `index.html` keeps the offer, because it may come before the app runs.
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};

/// The kinds of device whose way to an installed app differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    IPhone,
    IPad,
    Android,
    Computer,
}

impl Device {
    /// An iPad calls itself a Mac; the fingers it can feel give it away.
    fn of(user_agent: &str, fingers: i32) -> Device {
        let says = |word: &str| user_agent.contains(word);
        if says("iPhone") || says("iPod") {
            Device::IPhone
        } else if says("iPad") || (says("Macintosh") && fingers > 1) {
            Device::IPad
        } else if says("Android") {
            Device::Android
        } else {
            Device::Computer
        }
    }

    pub fn this() -> Device {
        let navigator = window().navigator();
        Device::of(&navigator.user_agent().unwrap_or_default(), navigator.max_touch_points())
    }
}

/// Runs in a window of its own, not in a tab.
pub fn installed() -> bool {
    let own_window = window().match_media("(display-mode: standalone)").ok().flatten().is_some_and(|m| m.matches());
    // Safari on an iPhone says it in its own way too
    own_window || js_sys::Reflect::get(&window().navigator(), &"standalone".into()).is_ok_and(|v| v.is_truthy())
}

const KEPT: &str = "fmInstall";

fn offer() -> Option<JsValue> {
    js_sys::Reflect::get(&window(), &KEPT.into()).ok().filter(JsValue::is_truthy)
}

/// What the browser says about installing, followed as long as the owner that asked lives.
#[derive(Clone, Copy)]
pub struct Installing {
    /// It would ask now.
    pub offered: RwSignal<bool>,
    pub done: RwSignal<bool>,
}

impl Installing {
    pub fn follow() -> Installing {
        let (offered, done) = (RwSignal::new(offer().is_some()), RwSignal::new(installed()));
        let came = window_event_listener_untyped("beforeinstallprompt", move |_| offered.set(true));
        let gone = window_event_listener_untyped("appinstalled", move |_| done.set(true));
        on_cleanup(move || {
            came.remove();
            gone.remove();
        });
        Installing { offered, done }
    }

    /// Let the browser ask. Call it from a tap, it answers to nothing else. An offer holds for one question: after a no there is none until the
    /// browser makes the next one.
    pub fn ask(self) {
        self.offered.set(false);
        let Some(event) = offer() else { return };
        let _ = js_sys::Reflect::set(&window(), &KEPT.into(), &JsValue::NULL);
        let prompt = js_sys::Reflect::get(&event, &"prompt".into()).ok().and_then(|p| p.dyn_into::<js_sys::Function>().ok());
        let asked = prompt.and_then(|p| p.call0(&event).ok()).and_then(|p| p.dyn_into::<js_sys::Promise>().ok());
        if let Some(asked) = asked {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = wasm_bindgen_futures::JsFuture::from(asked).await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Device;

    #[test]
    fn each_device_is_known_by_what_its_browser_says() {
        let of = |ua: &str, fingers| Device::of(ua, fingers);
        assert_eq!(of("Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 Version/26.0 Mobile Safari/604.1", 5), Device::IPhone);
        assert_eq!(of("Mozilla/5.0 (iPad; CPU OS 12_2 like Mac OS X) AppleWebKit/605.1.15", 5), Device::IPad);
        let mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
        assert_eq!(of(mac, 5), Device::IPad);
        assert_eq!(of(mac, 0), Device::Computer);
        assert_eq!(of("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/143.0.0.0 Mobile Safari/537.36", 5), Device::Android);
        assert_eq!(of("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/143.0.0.0 Safari/537.36", 10), Device::Computer, "a touch screen");
    }
}
