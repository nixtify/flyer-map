//! What the device keeps of an Aktion of the real server, so that the app starts without the network and loses no edit.
//!
//! Two kinds, kept apart on purpose. The outbox (edits the server has not confirmed) is small and must be safe the moment the person sees
//! an edit take effect: it goes to `localStorage`, which is written at once, and a write that fails is said, never swallowed. The copy of
//! the server's state can be many megabytes and can always be fetched again: it goes to IndexedDB, gathered to one write a second, so it
//! never takes the outbox's room. The one thing of the copy that must survive a kill at once, that it is stale, is a small mark beside the
//! outbox.
use super::{Inner, Server, INNER};
use fm_client::StoredBase;
use std::{cell::Cell, time::Duration};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/store.js")]
extern "C" {
    fn supported() -> bool;
    #[wasm_bindgen(catch)]
    async fn put(key: &str, text: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn get(key: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = removePrefix)]
    async fn remove_prefix(prefix: &str) -> Result<JsValue, JsValue>;
}

/// How long writes of the copy are gathered.
const GATHER: Duration = Duration::from_millis(1000);
/// Without IndexedDB the copy goes to `localStorage` only while it is this small, so that the outbox always has room.
const SMALL: usize = 512 * 1024;

thread_local! {
    /// A write of the copy is due.
    static DUE: Cell<bool> = const { Cell::new(false) };
    static LISTENING: Cell<bool> = const { Cell::new(false) };
    /// The outbox last went to the device whole.
    static SAFE: Cell<bool> = const { Cell::new(true) };
    /// There is room again since somebody last asked.
    static ROOM: Cell<bool> = const { Cell::new(false) };
}

fn local() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Something small beside the outbox, for the other tabs. `false`: it could not be written.
pub(super) fn put_small(key: &str, text: &str) -> bool {
    local().is_some_and(|s| s.set_item(key, text).is_ok())
}

pub(super) fn read_small(key: &str) -> Option<String> {
    local()?.get_item(key).ok().flatten()
}

pub(super) fn drop_small(key: &str) {
    if let Some(s) = local() {
        let _ = s.remove_item(key);
    }
}

/// Everything kept under keys that begin so.
pub(super) fn with_prefix(prefix: &str) -> Vec<(String, String)> {
    let Some(store) = local() else { return Vec::new() };
    let keys = (0..store.length().unwrap_or(0)).filter_map(|i| store.key(i).ok().flatten());
    keys.filter(|k| k.starts_with(prefix)).filter_map(|k| Some((k.clone(), store.get_item(&k).ok().flatten()?))).collect()
}

/// Would a new start of the app lose no edit?
pub fn outbox_safe() -> bool {
    SAFE.get()
}

/// Is there room again after there was none? Says so once.
pub(super) fn has_room_again() -> bool {
    ROOM.replace(false)
}

/// Keep the outbox now. `Err` when the device has no room for it even after giving up what can be fetched again.
pub fn keep_outbox(key: &str, json: &str) -> Result<(), ()> {
    let kept = write_outbox(key, json);
    if !SAFE.replace(kept.is_ok()) && kept.is_ok() {
        ROOM.set(true);
    }
    kept
}

fn write_outbox(key: &str, json: &str) -> Result<(), ()> {
    let store = local().ok_or(())?;
    if store.set_item(key, json).is_ok() {
        return Ok(());
    }
    // room: copies of the server's state that earlier builds kept here
    let n = store.length().unwrap_or(0);
    let old: Vec<String> = (0..n).filter_map(|i| store.key(i).ok().flatten()).filter(|k| k.starts_with("fm7/base/")).collect();
    for k in old {
        let _ = store.remove_item(&k);
    }
    // and what the log set aside: an edit is worth more
    let _ = store.remove_item(crate::diag::kept::ASIDE_KEY);
    store.set_item(key, json).map_err(|_| ())
}

/// The copy of the server's state changed: write it soon. That it is stale is marked at once.
pub fn keep_base_soon(stale_key: &str, stale: bool) {
    if stale {
        if let Some(s) = local() {
            let _ = s.set_item(stale_key, "1");
        }
    }
    if DUE.replace(true) {
        return;
    }
    // closed or put away within the gathering second: write what is due now, not never
    if !LISTENING.replace(true) {
        crate::platform::on_put_away(write_base);
    }
    leptos::prelude::set_timeout(write_base, GATHER);
}

fn write_base() {
    if !DUE.replace(false) {
        return;
    }
    let what = INNER.with(|i| {
        let guard = i.try_borrow().ok()?;
        match guard.as_ref()? {
            // (a tab that no longer leads writes nothing)
            Inner { server: Server::Remote(r), device, holds, .. } if r.may_write(device) => {
                let copy = device.base().keeping(|blatt| holds.lasting(blatt));
                Some((r.key("base"), r.key("stale"), serde_json::to_string(&copy).ok()?, device.base().stale, device.base().cursor))
            }
            _ => None,
        }
    });
    let Some((key, stale_key, json, stale, cursor)) = what else { return };
    wasm_bindgen_futures::spawn_local(async move {
        let started = crate::diag::now();
        let kept = supported() && put(&key, &json).await.is_ok();
        fm_diag::observe("store.save.base_ms", crate::diag::now() - started);
        fm_diag::observe("store.base.bytes", json.len() as f64);
        if supported() && !kept {
            fm_diag::count("store.save.failed", 1);
            fm_diag::emit(
                fm_diag::Level::Error,
                "store",
                Some("store.save.failed"),
                "Kopie ließ sich nicht in IndexedDB speichern",
                &[("bytes", json.len().into())],
            );
        }
        let Some(s) = local() else { return };
        if kept {
            // an older build kept the copy beside the outbox: that room is the outbox's again
            let _ = s.remove_item(&key);
        } else if json.len() <= SMALL {
            let _ = s.set_item(&key, &json);
        } else {
            return;
        }
        // only a fresh copy that is written ends the mark
        if !stale {
            let _ = s.remove_item(&stale_key);
        }
        // the stored outbox may now let go of what this copy holds: written again at once when it still holds something settled (else it
        // says so until the next edit, and signing out would ask about an edit that is at the server)
        INNER.with(|i| {
            if let Ok(mut guard) = i.try_borrow_mut() {
                if let Some(Inner { server: Server::Remote(r), device, .. }) = guard.as_mut() {
                    if r.key("base") == key && r.may_write(device) {
                        r.stored_cursor = cursor;
                        if r.stored.settling.iter().any(|(at, _)| *at <= cursor) {
                            let out = device.outbox().keeping(&r.stored.settling, r.stored_cursor);
                            if keep_outbox(&r.key("out"), &serde_json::to_string(&out).unwrap_or_default()).is_ok() {
                                r.stored = out;
                            }
                        }
                    }
                }
            }
        });
    });
}

/// The copy kept on this device, if any: from IndexedDB, else where an earlier build kept it.
pub async fn base(key: &str, stale_key: &str) -> Option<StoredBase> {
    let text = if supported() { get(key).await.ok().and_then(|v| v.as_string()) } else { None };
    let text = text.or_else(|| local()?.get_item(key).ok().flatten())?;
    let mut base: StoredBase = serde_json::from_str(&text).ok()?;
    if local().and_then(|s| s.get_item(stale_key).ok().flatten()).is_some() {
        base.stale = true;
    }
    Some(base)
}

/// The keys of what `person` kept in `localStorage`.
fn keys_of(store: &web_sys::Storage, person: &str) -> Vec<String> {
    let n = store.length().unwrap_or(0);
    let mine =
        |k: &String| ["out", "base", "stale", "note", "who", "no", "lauf", "away", "recent"].iter().any(|what| k.starts_with(&format!("fm7/{what}/{person}/")));
    (0..n).filter_map(|i| store.key(i).ok().flatten()).filter(mine).collect()
}

/// How many edits of `person` on this device the server has not confirmed yet (in any Aktion).
pub fn unsent(person: &str) -> usize {
    let Some(store) = local() else { return 0 };
    let keys = keys_of(&store, person);
    let texts = |what: &'static str| keys.iter().filter(move |k| k.starts_with(what)).filter_map(|k| store.get_item(k).ok().flatten());
    let kept: usize = texts("fm7/out/").filter_map(|t| serde_json::from_str::<fm_client::StoredOutbox>(&t).ok()).map(|o| o.waiting()).sum();
    // what the other tabs left and nobody took yet (each note of a tab holds what was in the one before)
    let mut left = std::collections::HashMap::new();
    for key in keys.iter().filter(|k| k.starts_with("fm7/note/")) {
        let note = store.get_item(key).ok().flatten().and_then(|t| serde_json::from_str::<fm_client::Untold>(&t).ok());
        let most = left.entry(key.rsplit_once('-').map(|(tab, _)| tab)).or_insert(0);
        *most = note.map_or(0, |n| n.len()).max(*most);
    }
    kept + left.values().sum::<usize>()
}

/// Take everything `person` kept on this device off it (signing out on a shared device), and the log with it. The pieces of map stay: they are no
/// one's. `Err`: something of it is still there. What fails keeps nothing else from going.
pub async fn forget(person: &str) -> Result<(), ()> {
    let small = local().is_none_or(|store| {
        for k in keys_of(&store, person) {
            let _ = store.remove_item(&k);
        }
        keys_of(&store, person).is_empty()
    });
    let base = !supported() || remove_prefix(&format!("fm7/base/{person}/")).await.is_ok();
    let meldungen = super::meldung::forget(person).await.is_ok();
    let log = crate::diag::forget().await.is_ok();
    let all = small && base && meldungen && log;
    if !all {
        fm_diag::emit(fm_diag::Level::Error, "store", Some("store.forget.failed"), "Beim Abmelden ließ sich nicht alles löschen", &[]);
    }
    all.then_some(()).ok_or(())
}
