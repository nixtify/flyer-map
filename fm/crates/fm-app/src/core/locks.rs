//! Web Locks: what only one tab of this browser may do at a time.
use std::{cell::RefCell, collections::HashSet, future::Future, rc::Rc};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};

thread_local! {
    /// What this tab is doing, in a browser without locks.
    static DOING: RefCell<HashSet<String>> = RefCell::default();
}

/// `navigator.locks` and its `request` (web-sys has them only behind its unstable switch).
pub(super) fn locks() -> Option<(JsValue, js_sys::Function)> {
    let navigator = web_sys::window()?.navigator();
    let locks = js_sys::Reflect::get(&navigator, &"locks".into()).ok().filter(|l| l.is_object())?;
    let request = js_sys::Reflect::get(&locks, &"request".into()).ok()?.dyn_into().ok()?;
    Some((locks, request))
}

/// A promise, and what fulfils it.
fn promise() -> (js_sys::Promise, js_sys::Function) {
    let slot = Rc::new(RefCell::new(None));
    let inside = slot.clone();
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        inside.replace(Some(resolve));
    });
    // (a promise runs what it is made with at once)
    let resolve = slot.take().unwrap_or_default();
    (promise, resolve)
}

/// Gives the lock back when dropped.
struct Held(js_sys::Function);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.0.call0(&JsValue::NULL);
    }
}

/// Do `work` unless it is being done already, here or in another tab: then `None`, at once. A browser without locks
/// tells only within a tab.
pub(super) async fn if_free<T>(name: &str, work: impl Future<Output = T>) -> Option<T> {
    let Some((locks, request)) = locks() else {
        if !DOING.with_borrow_mut(|doing| doing.insert(name.to_string())) {
            return None;
        }
        let done = work.await;
        DOING.with_borrow_mut(|doing| doing.remove(name));
        return Some(done);
    };
    let (answer, tell) = promise();
    let (held, release) = promise();
    let _held = Held(release);
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"ifAvailable".into(), &true.into());
    let told = tell.clone();
    let granted = Closure::once_into_js(move |lock: JsValue| -> JsValue {
        let free = lock.is_object();
        let _ = told.call1(&JsValue::NULL, &free.into());
        if free {
            held.into()
        } else {
            JsValue::UNDEFINED
        }
    });
    let asked = request.call3(&locks, &name.into(), &options, &granted).ok().and_then(|p| p.dyn_into::<js_sys::Promise>().ok());
    wasm_bindgen_futures::spawn_local(async move {
        // the browser refuses to lock at all: as if it had none (told already, this changes nothing)
        let refused = match asked {
            Some(asked) => wasm_bindgen_futures::JsFuture::from(asked).await.is_err(),
            None => true,
        };
        if refused {
            let _ = tell.call1(&JsValue::NULL, &true.into());
        }
    });
    let free = wasm_bindgen_futures::JsFuture::from(answer).await.is_ok_and(|free| free.is_truthy());
    if free {
        Some(work.await)
    } else {
        None
    }
}
