//! The way back that belongs to the browser: the button or gesture of Android, the arrow of a browser window. Everything that opens over the
//! map says how many steps deep it is ([`closes`]); the browser's history holds as many steps of ours, and going back takes the latest one.
//! Nothing else in the app touches the history.
//!
//! Every step is pushed when its thing opens, by the finger that opened it. One step that is pushed again after each way back would do on
//! paper, but a browser passes over steps that a page adds without having been touched.
use leptos::prelude::*;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::JsValue;

/// Where the browser's history stands and where it should. Its steps are numbered from the one the app was opened on (0), the number is
/// their state. Going back in it is only answered later (`popstate`), and things may open and close before that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Steps {
    at: i32,
    /// How many steps are open.
    open: i32,
    /// On the way back by itself: the next answer is to that.
    leaving: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Todo {
    Nothing,
    /// Add the steps with these numbers.
    Push(i32, i32),
    Go(i32),
    /// The person went back: so many open steps close.
    Close(i32),
}

impl Steps {
    fn turned(&mut self, open: i32) -> Todo {
        self.open = open;
        self.settle()
    }

    fn settle(&mut self) -> Todo {
        let (at, to) = (self.at, self.open);
        if self.leaving || at == to {
            Todo::Nothing
        } else if at < to {
            self.at = to;
            Todo::Push(at + 1, to)
        } else {
            self.leaving = true;
            Todo::Go(to - at)
        }
    }

    fn popped(&mut self, at: i32) -> Todo {
        self.at = at;
        if std::mem::take(&mut self.leaving) {
            return self.settle();
        }
        let closed = (self.open - at).clamp(0, self.open);
        self.open -= closed;
        if closed > 0 {
            Todo::Close(closed)
        } else {
            // forward onto a step whose thing is long closed: there is nothing there
            self.settle()
        }
    }

    /// The browser added a step by itself (a link into the app, followed while it is open): what is open stays open, and the step goes.
    fn followed(&mut self) -> Todo {
        self.at += 1;
        self.settle()
    }
}

/// Something that can open over the map: how deep it is open, and one step back in it.
#[derive(Clone)]
struct Layer {
    id: u32,
    open: bool,
    depth: Signal<usize>,
    back: Rc<dyn Fn()>,
}

type Hears = Rc<dyn Fn(&str)>;

#[derive(Default)]
struct Way {
    steps: Steps,
    /// What is open stands behind what is not, the latest last.
    layers: Vec<Layer>,
    next: u32,
    /// Who hears of a link that was followed.
    on_link: Option<Hears>,
}

thread_local! {
    static WAY: RefCell<Option<Way>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Way) -> T) -> T {
    WAY.with_borrow_mut(|way| f(way.get_or_insert_default()))
}

/// Before anything opens: number the step the app was opened on, and leave the steps of before a reload.
pub fn start() {
    let Ok(history) = window().history() else { return };
    let _ = window_event_listener(leptos::ev::popstate, |e| match e.state().as_f64() {
        Some(at) => went(at as i32),
        None => followed(),
    });
    let before = history.state().ok().and_then(|s| s.as_f64()).map(|n| n as i32);
    if before.is_none() {
        name_step(None);
    }
    act(with(|way| {
        way.steps.at = before.unwrap_or(0);
        way.steps.settle()
    }));
}

/// Give the step the history stands on its number, and another address.
fn name_step(url: Option<&str>) {
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&JsValue::from(with(|way| way.steps.at)), "", url);
    }
}

/// The address says something that was done with now: from here on it is this one.
pub fn rename(url: &str) {
    name_step(Some(url));
}

/// Take what stands behind the `#` out of the address, so that the history does not keep it, and answer it.
pub fn take_hash() -> Option<String> {
    let at = window().location();
    let hash = at.hash().ok().filter(|h| !h.is_empty())?;
    let without = format!("{}{}", at.pathname().ok()?, at.search().ok()?);
    name_step(Some(&without));
    Some(hash)
}

/// `f` hears what stood behind the `#` of a link into the app that was followed while it is open.
pub fn on_link(f: impl Fn(&str) + 'static) {
    with(|way| way.on_link = Some(Rc::new(f)));
}

fn act(todo: Todo) {
    let Ok(history) = window().history() else { return };
    // (a browser that refuses leaves the step out: the app works on, only without this way back)
    let _ = match todo {
        Todo::Push(from, to) => (from..=to).try_for_each(|n| history.push_state_with_url(&JsValue::from(n), "", None)),
        Todo::Go(by) => history.go_with_delta(by),
        Todo::Nothing | Todo::Close(_) => Ok(()),
    };
}

/// The history stands on this step now.
fn went(at: i32) {
    let todo = with(|way| way.steps.popped(at));
    if let Todo::Close(n) = todo {
        for _ in 0..n {
            // the latest that is still open
            let layers = sorted();
            if let Some(top) = layers.iter().rfind(|l| l.open) {
                (top.back)();
            }
        }
        turned();
    } else {
        act(todo);
    }
}

/// The history stands on a step the browser added.
fn followed() {
    let todo = with(|way| way.steps.followed());
    name_step(None);
    let hash = take_hash();
    act(todo);
    let on_link = with(|way| way.on_link.clone());
    if let Some((hash, on_link)) = hash.zip(on_link) {
        on_link(&hash);
    }
}

/// The layers as they are now: what opened since the last time is the latest.
fn sorted() -> Vec<Layer> {
    // (asked outside of `with`: what computes a depth may do anything)
    let open: Vec<bool> = with(|way| way.layers.clone()).iter().map(|l| depth(l) > 0).collect();
    with(|way| {
        let before = std::mem::take(&mut way.layers);
        let (new, mut old): (Vec<_>, Vec<_>) = before.into_iter().zip(open).partition(|(l, open)| *open && !l.open);
        old.extend(new);
        way.layers = old.into_iter().map(|(l, open)| Layer { open, ..l }).collect();
        way.layers.clone()
    })
}

fn depth(layer: &Layer) -> usize {
    layer.depth.try_get_untracked().unwrap_or(0)
}

/// Something opened or closed. All of it is looked at together: what closes as another thing opens leaves its step to that.
fn turned() {
    let open: usize = sorted().iter().map(depth).sum();
    act(with(|way| way.steps.turned(open as i32)));
}

/// Something that opens over the map, `depth` steps deep (0: closed): the way back of the device calls `back` for one step of it. Of several
/// the one opened last goes first.
pub fn closes(depth: Signal<usize>, back: impl Fn() + 'static) {
    let id = with(|way| {
        way.next += 1;
        way.layers.push(Layer { id: way.next, open: false, depth, back: Rc::new(back) });
        way.next
    });
    Effect::new(move |_| {
        depth.track();
        turned();
    });
    on_cleanup(move || {
        with(|way| way.layers.retain(|l| l.id != id));
        turned();
    });
}

#[cfg(test)]
#[path = "back_tests.rs"]
mod tests;
