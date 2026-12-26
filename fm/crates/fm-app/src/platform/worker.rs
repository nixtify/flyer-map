//! The service worker as the app sees it (`web-sw/sw.js` keeps the files of a build; `index.html` registers it): is a newer build on the
//! device, look for one, let it take over.
use std::cell::RefCell;
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{ServiceWorkerContainer, ServiceWorkerRegistration, ServiceWorkerState};

thread_local! {
    static REGISTERED: RefCell<Option<ServiceWorkerRegistration>> = const { RefCell::new(None) };
}

/// What `sw.js` listens for.
const TAKE_OVER: &str = "take-over";

/// `None` where there are no service workers (an old browser, a page without https).
fn container() -> Option<ServiceWorkerContainer> {
    let navigator = web_sys::window()?.navigator();
    js_sys::Reflect::get(&navigator, &"serviceWorker".into()).ok()?.dyn_into().ok()
}

/// Can a build be kept on this device at all?
pub fn there() -> bool {
    container().is_some()
}

fn hear(target: &web_sys::EventTarget, event: &str, f: impl FnMut() + 'static) {
    let heard = Closure::<dyn FnMut()>::new(f);
    let _ = target.add_event_listener_with_callback(event, heard.as_ref().unchecked_ref());
    // for the life of the page (or of the build it is about)
    heard.forget();
}

/// `arrived`: a newer build is complete on the device and waits. `taken_over`: another build serves this page from now on (not said for the
/// first one, which only makes the running build available offline). `dropped`: one that was loading did not become complete.
pub fn watch(arrived: impl Fn() + Clone + 'static, taken_over: impl Fn() + 'static, dropped: impl Fn() + Clone + 'static) {
    let Some(container) = container() else { return };
    let served = std::cell::Cell::new(container.controller().is_some());
    hear(&container, "controllerchange", move || {
        if served.replace(true) {
            taken_over();
        }
    });
    wasm_bindgen_futures::spawn_local(async move {
        // resolves once a build is on the device: before that there is nothing to change from
        let Ok(ready) = container.ready() else { return };
        let Ok(reg) = JsFuture::from(ready).await.map(|r| r.unchecked_into::<ServiceWorkerRegistration>()) else { return };
        if reg.waiting().is_some() {
            arrived();
        }
        if let Some(coming) = reg.installing() {
            follow(coming, arrived.clone(), dropped.clone());
        }
        let found = reg.clone();
        hear(&reg, "updatefound", move || {
            if let Some(coming) = found.installing() {
                follow(coming, arrived.clone(), dropped.clone());
            }
        });
        REGISTERED.with(|r| *r.borrow_mut() = Some(reg));
    });
}

/// Told when this one is complete. One that fails (a file missing or damaged) is thrown away by the browser; the next look tries again.
fn follow(coming: web_sys::ServiceWorker, arrived: impl Fn() + 'static, dropped: impl Fn() + 'static) {
    let worker = coming.clone();
    let whole = std::cell::Cell::new(false);
    hear(&coming, "statechange", move || match worker.state() {
        ServiceWorkerState::Installed => {
            whole.set(true);
            arrived();
        }
        // a whole one ends too, when the next one replaces it
        ServiceWorkerState::Redundant if !whole.get() => {
            fm_diag::count("app.update.dropped", 1);
            dropped();
        }
        _ => {}
    });
}

/// What a look for a newer build found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looked {
    /// This is the newest one.
    Newest,
    /// A newer one is being loaded.
    Coming,
    /// A newer one is complete on the device.
    Waiting,
    /// The server did not answer.
    NoAnswer,
}

/// Ask the server for a newer build; what it finds is loaded in the background.
pub fn look() {
    // without a network there is no answer: the next look asks again
    wasm_bindgen_futures::spawn_local(async {
        look_now().await;
    });
}

pub async fn look_now() -> Looked {
    // nothing kept on the device yet: this page came from the server just now
    let Some(reg) = REGISTERED.with(|r| r.borrow().clone()) else { return Looked::Newest };
    let Ok(asked) = reg.update() else { return Looked::NoAnswer };
    let answered = JsFuture::from(asked).await.is_ok();
    if reg.waiting().is_some() {
        Looked::Waiting
    } else if reg.installing().is_some() {
        Looked::Coming
    } else if answered {
        Looked::Newest
    } else {
        Looked::NoAnswer
    }
}

/// Let the waiting build take over (`taken_over` follows). `false`: none waits.
pub fn take_over() -> bool {
    REGISTERED.with(|r| r.borrow().as_ref().and_then(|reg| reg.waiting())).is_some_and(|w| w.post_message(&TAKE_OVER.into()).is_ok())
}
