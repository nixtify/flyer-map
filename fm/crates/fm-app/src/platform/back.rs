//! The way back that belongs to the browser: the button or gesture of Android, the arrow of a browser window. Everything that opens over the
//! map says how many steps deep it is ([`closes`]); the browser's history holds as many steps of ours, and going back takes the latest one.
//!
//! Every step is pushed when its thing opens, by the finger that opened it. One step that is pushed again after each way back would do on
//! paper, but a browser passes over steps that a page adds without having been touched.
use leptos::prelude::*;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::JsValue;

/// Where the browser's history stands and where it should. Its steps are numbered, the number is their state. Going back in it is only
/// answered later (`popstate`), and things may open and close before that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Steps {
    /// The step the history stood on with nothing open (after a reload it may not be the first).
    base: i32,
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
        let (at, to) = (self.at, self.base + self.open);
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
        let closed = (self.base + self.open - at).clamp(0, self.open);
        self.base = self.base.min(at);
        self.open -= closed;
        if closed > 0 {
            Todo::Close(closed)
        } else {
            // forward onto a step whose thing is long closed: there is nothing there
            self.settle()
        }
    }
}

/// Something that is open over the map: how deep, and one step back in it.
#[derive(Clone)]
struct Layer {
    id: u32,
    depth: Signal<usize>,
    back: Rc<dyn Fn()>,
}

#[derive(Default)]
struct Way {
    steps: Steps,
    /// What is open, the latest last.
    layers: Vec<Layer>,
    next: u32,
}

thread_local! {
    static WAY: RefCell<Option<Way>> = const { RefCell::new(None) };
}

fn number(state: &JsValue) -> i32 {
    state.as_f64().map_or(0, |n| n as i32)
}

fn with<T>(f: impl FnOnce(&mut Way) -> T) -> T {
    WAY.with_borrow_mut(|way| {
        f(way.get_or_insert_with(|| {
            let _ = window_event_listener(leptos::ev::popstate, |e| went(number(&e.state())));
            let at = window().history().and_then(|h| h.state()).map_or(0, |s| number(&s));
            Way { steps: Steps { base: at, at, ..Steps::default() }, ..Way::default() }
        }))
    })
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
            // the latest that is still open (its effect may not have run yet)
            let top = with(|way| way.layers.iter().rfind(|l| l.depth.try_get_untracked().unwrap_or(0) > 0).cloned());
            if let Some(top) = top {
                (top.back)();
            }
        }
        turned();
    } else {
        act(todo);
    }
}

fn turned() {
    let layers = with(|way| way.layers.clone());
    let open: usize = layers.iter().filter_map(|l| l.depth.try_get_untracked()).sum();
    act(with(|way| way.steps.turned(open as i32)));
}

/// Something that opens over the map, `depth` steps deep (0: closed): the way back of the device calls `back` for one step of it. Of several
/// the one opened last goes first.
pub fn closes(depth: Signal<usize>, back: impl Fn() + 'static) {
    let back: Rc<dyn Fn()> = Rc::new(back);
    let id = with(|way| {
        way.next += 1;
        way.next
    });
    let back = StoredValue::new_local(back);
    Effect::new(move |_| {
        let open = depth.get() > 0;
        with(|way| {
            let there = way.layers.iter().position(|l| l.id == id);
            match (there, open) {
                (None, true) => way.layers.push(Layer { id, depth, back: back.get_value() }),
                (Some(at), false) => {
                    way.layers.remove(at);
                }
                _ => {}
            }
        });
        turned();
    });
    on_cleanup(move || {
        with(|way| way.layers.retain(|l| l.id != id));
        turned();
    });
}

#[cfg(test)]
mod tests {
    use super::{Steps, Todo::*};

    #[test]
    fn a_step_back_closes_one_thing() {
        let mut s = Steps::default();
        assert_eq!(s.turned(1), Push(1, 1));
        assert_eq!(s.turned(2), Push(2, 2));
        assert_eq!(s.popped(1), Close(1));
        assert_eq!(s.turned(1), Nothing, "the step is used up");
        assert_eq!(s.popped(0), Close(1));
        assert_eq!(s.turned(0), Nothing, "the next one is the browser's");
    }

    #[test]
    fn closed_in_the_app_their_steps_go_too() {
        let mut s = Steps::default();
        s.turned(3);
        assert_eq!(s.turned(0), Go(-3));
        assert_eq!(s.popped(0), Nothing);
        assert_eq!(s, Steps::default());
    }

    #[test]
    fn opened_again_before_the_steps_are_gone() {
        let mut s = Steps::default();
        s.turned(2);
        s.turned(0);
        assert_eq!(s.turned(1), Nothing, "not yet: the steps on their way out would take the new one along");
        assert_eq!(s.popped(0), Push(1, 1));
        assert_eq!(s.popped(0), Close(1));
    }

    #[test]
    fn several_steps_at_once() {
        let mut s = Steps::default();
        s.turned(3);
        assert_eq!(s.popped(1), Close(2));
        assert_eq!(s.turned(1), Nothing);
    }

    #[test]
    fn what_could_not_close_gets_its_step_again() {
        let mut s = Steps::default();
        s.turned(1);
        assert_eq!(s.popped(0), Close(1));
        assert_eq!(s.turned(1), Push(1, 1));
    }

    #[test]
    fn forward_leads_nowhere() {
        let mut s = Steps::default();
        s.turned(1);
        s.popped(0);
        assert_eq!(s.popped(1), Go(-1));
        assert_eq!(s.popped(0), Nothing);
    }

    #[test]
    fn a_reload_starts_where_the_history_stands() {
        let mut s = Steps { base: 2, at: 2, ..Steps::default() };
        assert_eq!(s.turned(1), Push(3, 3));
        assert_eq!(s.popped(2), Close(1));
        assert_eq!(s.popped(1), Nothing, "a step from before");
        assert_eq!(s.turned(1), Push(2, 2));
    }
}
