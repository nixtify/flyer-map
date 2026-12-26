//! The log on the device beyond the page: every few seconds, and when the page is put away, what is new goes to IndexedDB. `fm_diag::kept` says what
//! is written and what has to go (1 MB, seven days). It leaves the device only with a report. Recording itself writes nothing: a mark costs no more
//! than before.
//!
//! IndexedDB answers later, and a page that crashes or is reloaded has no later. So warnings and errors go to `localStorage` at once, and when the page
//! is put away everything not written yet does: the next page takes it over.
use fm_diag::{
    kept::{self, Line, Put, Writer},
    Event,
};
use std::{cell::RefCell, time::Duration};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(module = "/js/store.js")]
extern "C" {
    fn supported() -> bool;
    fn swap(gone: Vec<String>, key: &str, text: &str) -> js_sys::Promise;
    #[wasm_bindgen(js_name = removeAll)]
    fn remove_all(gone: Vec<String>) -> js_sys::Promise;
    #[wasm_bindgen(js_name = removePrefix)]
    fn remove_prefix(prefix: &str) -> js_sys::Promise;
    fn keys(prefix: &str) -> js_sys::Promise;
    fn get(key: &str) -> js_sys::Promise;
}

/// The lines set aside in `localStorage`, until IndexedDB has them.
pub const ASIDE_KEY: &str = "fm-diag-tail";
const ASIDE: usize = 200;
const EVERY: Duration = Duration::from_secs(20);

thread_local! {
    static WRITER: RefCell<Option<Writer>> = const { RefCell::new(None) };
    /// When this page started: what tells its chunks from those of others.
    static PAGE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// What the page before had set aside.
    static LEFT: RefCell<Vec<Line>> = const { RefCell::new(Vec::new()) };
    static PREVIOUS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

fn aside() -> Vec<Line> {
    crate::platform::kept(ASIDE_KEY).map(|t| kept::lines(&t)).unwrap_or_default()
}

fn set_aside(lines: &[Line]) {
    crate::platform::keep(ASIDE_KEY, &kept::text(&lines[lines.len().saturating_sub(ASIDE)..]));
}

/// A warning or an error: it may be the last thing this page does. Added to the text as it is, so that a page full of errors does not read them all
/// again with each.
pub(super) fn at_once(e: &Event) {
    let mut text = crate::platform::kept(ASIDE_KEY).unwrap_or_default();
    if text.matches('\n').count() >= ASIDE {
        text.drain(..=text.find('\n').unwrap_or(0));
    }
    text.push_str(&kept::text(&[Line::Event(e.clone())]));
    crate::platform::keep(ASIDE_KEY, &text);
}

/// Begin to keep the log of this page.
pub(super) fn start() {
    let left = aside();
    // also without what cannot be read: `at_once` adds to the text as it is
    set_aside(&left);
    LEFT.with(|l| l.borrow_mut().clone_from(&left));
    PREVIOUS.with(|p| *p.borrow_mut() = events(left.clone()));
    if !supported() {
        // nothing will ever take them over: they are for this page only
        set_aside(&[]);
        return;
    }
    PAGE.set(super::wall());
    WRITER.with(|w| *w.borrow_mut() = Some(Writer::new(PAGE.get(), &super::version(), left)));
    crate::platform::on_put_away(put_away);
    let _ = leptos::prelude::set_interval_with_handle(write, EVERY);
}

fn events(lines: Vec<Line>) -> Vec<Event> {
    lines.into_iter().filter_map(|l| if let Line::Event(e) = l { Some(e) } else { None }).collect()
}

/// The page is hidden or left.
fn put_away() {
    let new = WRITER.with(|w| super::with(|r| w.borrow().as_ref().map(|w| w.unwritten(r)))).flatten().unwrap_or_default();
    if !new.is_empty() {
        set_aside(&kept::whole([aside(), new].concat()));
        write();
    }
}

/// Write what is new.
fn write() {
    let started = super::now();
    let puts = WRITER.with(|w| {
        let mut w = w.borrow_mut();
        super::with(|r| w.as_mut().map(|w| w.next(r)).unwrap_or_default()).unwrap_or_default()
    });
    if puts.is_empty() {
        return;
    }
    // all of them are handed over now: a page that is being left does not come back to the second one
    let asked: Vec<(Put, js_sys::Promise)> = puts.into_iter().map(|p| (swap(p.gone.clone(), &p.key, &p.text), p)).map(|(asked, p)| (p, asked)).collect();
    fm_diag::observe("diag.write_ms", super::now() - started);
    wasm_bindgen_futures::spawn_local(async move {
        for (put, asked) in asked {
            if JsFuture::from(asked).await.is_err() {
                // counted, not logged: a line about it would be the next thing that cannot be written
                fm_diag::count("diag.write.failed", 1);
                continue;
            }
            let before = aside();
            let had = before.len();
            let needed = WRITER.with(|w| {
                let mut w = w.borrow_mut();
                let w = w.as_mut()?;
                w.written(&put);
                super::with(|r| w.still_needed(r, before, &put))
            });
            if let Some(needed) = needed.filter(|n| n.len() < had) {
                set_aside(&needed);
            }
            if put.begins {
                let gone = kept::surplus(&all_keys().await, super::wall());
                if !gone.is_empty() {
                    let _ = JsFuture::from(remove_all(gone)).await;
                }
            }
        }
    });
}

async fn all_keys() -> Vec<String> {
    let found = JsFuture::from(keys(kept::PREFIX)).await.map(|v| js_sys::Array::from(&v)).unwrap_or_default();
    found.iter().filter_map(|k| k.as_string()).collect()
}

/// The newest of the log, about `bytes` of it, whichever page it is from.
pub(super) async fn newest(bytes: usize) -> Vec<Line> {
    let mut lines = aside();
    if supported() {
        for key in kept::newest(&all_keys().await, bytes) {
            let text = JsFuture::from(get(&key)).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
            lines.extend(kept::lines(&text));
        }
    }
    lines
}

/// Read what the page before kept; [`previous`] has it afterwards.
pub async fn read_previous() {
    if !supported() {
        return;
    }
    let mut lines = LEFT.with(|l| l.borrow().clone());
    for key in kept::page_before(&all_keys().await, PAGE.get()) {
        let text = JsFuture::from(get(&key)).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
        lines.extend(kept::lines(&text));
    }
    PREVIOUS.with(|p| *p.borrow_mut() = events(kept::whole(lines)));
}

/// What the page before recorded: what it had set aside, after [`read_previous`] all of it.
pub fn previous() -> Vec<Event> {
    PREVIOUS.with(|p| p.borrow().clone())
}

pub(super) async fn forget() -> Result<(), ()> {
    set_aside(&[]);
    LEFT.with(|l| l.borrow_mut().clear());
    PREVIOUS.with(|p| p.borrow_mut().clear());
    if supported() {
        // before the next write: the chunk so far must not come back with it
        WRITER.with(|w| *w.borrow_mut() = Some(Writer::new(PAGE.get(), &super::version(), Vec::new())));
        JsFuture::from(remove_prefix(kept::PREFIX)).await.map_err(|_| ())?;
    }
    Ok(())
}
