//! The app open in several tabs of this browser (ARCHITEKTUR.md §4.2, `fm_client::Untold`): who leads is settled by a Web Lock, which the browser
//! gives to the next tab the moment the one that holds it closes. What the tabs tell each other lies in `localStorage`, where a write is safe at
//! once and the browser tells every other tab of it: the outbox of the tab that leads, the notes of the others, and what the server refused.
use super::{now, remote::Remote, store, Core, Heard, Inner, Server, INNER};
use fm_client::{Do, Errand, Errands, StoredOutbox, Untold};
use fm_domain::Reason;
use leptos::prelude::{window_event_listener, WindowListenerHandle};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};

/// This tab in the queue for one Aktion of one person. Dropped, it gives the lead up.
pub struct Seat {
    /// The name of this tab in its stamps.
    node: String,
    errands: Errands,
    ask: Rc<Ask>,
    /// It could be written down that this tab leads.
    signed: bool,
    /// It leads, and said that another one should.
    away: bool,
    /// Somebody has led here since the person signed in: if the device no longer says who, they signed out.
    known: bool,
    events: Option<WindowListenerHandle>,
}

/// One request for the lock.
#[derive(Default)]
struct Ask {
    granted: Cell<bool>,
    /// Nobody waits for it any more.
    over: Cell<bool>,
    /// Gives the lock back.
    release: RefCell<Option<js_sys::Function>>,
    /// Ends the waiting.
    abort: RefCell<Option<web_sys::AbortController>>,
}

impl Ask {
    fn end(&self) {
        self.over.set(true);
        if let Some(abort) = self.abort.take() {
            abort.abort();
        }
        if let Some(release) = self.release.take() {
            let _ = release.call0(&JsValue::NULL);
        }
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.ask.end();
        if let Some(events) = self.events.take() {
            events.remove();
        }
    }
}

/// `navigator.locks` and its `request` (web-sys has them only behind its unstable switch).
fn locks() -> Option<(JsValue, js_sys::Function)> {
    let navigator = web_sys::window()?.navigator();
    let locks = js_sys::Reflect::get(&navigator, &"locks".into()).ok().filter(|l| l.is_object())?;
    let request = js_sys::Reflect::get(&locks, &"request".into()).ok()?.dyn_into().ok()?;
    Some((locks, request))
}

/// Ask for the lock: in the queue, or at once from whoever holds it (`steal`). `None`: this browser has none.
fn ask(core: Core, name: String, steal: bool) -> Option<Rc<Ask>> {
    let (locks, request) = locks()?;
    let ask = Rc::new(Ask::default());
    let options = js_sys::Object::new();
    if steal {
        js_sys::Reflect::set(&options, &"steal".into(), &true.into()).ok()?;
    } else {
        let abort = web_sys::AbortController::new().ok()?;
        js_sys::Reflect::set(&options, &"signal".into(), &abort.signal()).ok()?;
        ask.abort.replace(Some(abort));
    }
    let mine = ask.clone();
    // the lock is held for as long as the promise this answers with is open
    let granted = Closure::once_into_js(move |_: JsValue| {
        js_sys::Promise::new(&mut |resolve, _| {
            if mine.over.get() {
                let _ = resolve.call0(&JsValue::NULL);
                return;
            }
            mine.granted.set(true);
            mine.release.replace(Some(resolve));
            wasm_bindgen_futures::spawn_local(async move { core.lead() });
        })
    });
    let held: js_sys::Promise = request.call3(&locks, &name.into(), &options, &granted).ok()?.dyn_into().ok()?;
    let mine = ask.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let robbed = wasm_bindgen_futures::JsFuture::from(held).await.is_err() && mine.granted.get() && !mine.over.get();
        if robbed {
            core.wait_again();
        }
    });
    Some(ask)
}

impl Remote {
    /// Take a seat among the tabs of this browser. `false`: it cannot tell them apart, and this one leads as if it were the only one.
    pub(super) fn sit_down(&mut self, core: Core, node: &str) -> bool {
        let Some(ask) = ask(core, self.key("writer"), false) else { return false };
        let events = window_event_listener(leptos::ev::storage, move |e| core.stored_elsewhere(e.key(), e.new_value()));
        self.seat = Some(Seat { node: node.to_string(), errands: Errands::seated(now()), ask, signed: false, away: false, known: false, events: Some(events) });
        true
    }

    /// The outbox changed in a tab that does not lead: leave what is new in it for the one that does. `Err`: the device has no room.
    pub(super) fn hand_over(&mut self, core: Core, device: &fm_client::Device) -> Result<(), ()> {
        let errand = self.seat.as_mut().and_then(|seat| seat.errands.hand_over(device, now()));
        self.run_errand(core, errand)
    }

    fn run_errand(&mut self, core: Core, errand: Option<Errand>) -> Result<(), ()> {
        let name = self.key("writer");
        let notes = self.key("note");
        let Some(seat) = self.seat.as_mut() else { return Ok(()) };
        match errand {
            Some(Errand::Leave(n, note)) => {
                let left = store::keep_outbox(&format!("{notes}/{}-{n}", seat.node), &serde_json::to_string(&note).unwrap_or_default());
                left.inspect_err(|()| seat.errands.not_left())
            }
            Some(Errand::Relieve) => {
                fm_diag::count("sync.tab.relieved", 1);
                seat.ask.end();
                if let Some(ask) = ask(core, name, true) {
                    seat.ask = ask;
                }
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Another tab leads. What the device had no room for is in no stored outbox: it is handed over at once.
    fn step_back(&mut self, core: Core, device: &mut fm_client::Device, at: u64) {
        device.step_back(self.stored.clone(), self.stored_outbox().unwrap_or_default(), at);
        // (no room still: tried again as time passes)
        let _ = self.hand_over(core, device);
    }

    /// The notes on the device, by key.
    pub(super) fn notes(&self) -> Vec<(String, Untold)> {
        let notes = store::with_prefix(&format!("{}/", self.key("note")));
        notes.into_iter().filter_map(|(key, text)| Some((key, serde_json::from_str(&text).ok()?))).collect()
    }

    /// Does this tab still lead, as far as the device says? It may have been frozen and relieved without hearing of it.
    pub(super) fn may_write(&self, device: &fm_client::Device) -> bool {
        let signed = self.seat.as_ref().filter(|seat| seat.signed);
        device.leads() && signed.is_none_or(|seat| store::read_small(&self.key("who")).as_ref() == Some(&seat.node))
    }

    /// The other tabs are told what the server refused: the person may be looking at one of them.
    pub(super) fn pass_on(&self, heard: &Heard) {
        let refused = match heard {
            Heard::No(reason) => Some(reason),
            Heard::Later => None,
            _ => return,
        };
        if self.seat.is_some() {
            // (the time makes it a change also when the same is refused twice)
            store::put_small(&self.key("no"), &serde_json::to_string(&(now(), refused)).unwrap_or_default());
        }
    }
}

/// Before anything happens to the device: a tab that no longer leads steps back, and one whose note was taken knows it. `None`: what the
/// person kept here was taken off the device (they signed out in another tab).
pub(super) fn look(inner: &mut Inner, core: Core, at: u64) -> Option<()> {
    let Inner { server: Server::Remote(r), device, .. } = inner else { return Some(()) };
    let (led, notes) = (store::read_small(&r.key("who")).is_some(), r.key("note"));
    if let Some(seat) = r.seat.as_mut() {
        let node = &seat.node;
        seat.errands.catch_up(device, |n| store::read_small(&format!("{notes}/{node}-{n}")).is_some());
        seat.known |= led;
        if seat.known && !led {
            return None;
        }
    }
    if device.leads() && !r.may_write(device) {
        r.step_back(core, device, at);
    }
    Some(())
}

/// Time passes: a tab that leads and is not seen, or can send nothing any more, says so; one that does not lead sees to its notes.
pub(super) fn tick(inner: &mut Inner, core: Core, at: u64) {
    let Inner { server: Server::Remote(r), device, .. } = inner else { return };
    let shown = !leptos::prelude::document().hidden();
    if device.leads() {
        // notes that had to lie while the device had no room
        if store::has_room_again() {
            wasm_bindgen_futures::spawn_local(async move { core.take_notes() });
        }
        let (key, may_write) = (r.key("away"), r.may_write(device));
        let away = !shown || device.is_shut();
        if let Some(seat) = r.seat.as_mut().filter(|seat| may_write && seat.signed && seat.away != away) {
            seat.away = away;
            if away {
                store::put_small(&key, &seat.node);
            } else {
                store::drop_small(&key);
            }
        }
        return;
    }
    let away = store::read_small(&r.key("away")).is_some_and(|node| store::read_small(&r.key("who")) == Some(node));
    let errand = r.seat.as_mut().and_then(|seat| seat.errands.tick(device, shown, away, at));
    // (no room: said when the edit was made)
    let _ = r.run_errand(core, errand);
}

impl Core {
    /// The lock is this tab's: it leads from now on.
    fn lead(self) {
        let _ = self.change(|inner, at| {
            let Inner { server: Server::Remote(r), device, .. } = inner else { return ((), Vec::new()) };
            let (who, gone, stored) = (r.key("who"), r.key("away"), r.stored_outbox().unwrap_or_default());
            let Some(seat) = r.seat.as_mut().filter(|seat| seat.ask.granted.get()) else { return ((), Vec::new()) };
            (seat.signed, seat.away) = (store::put_small(&who, &seat.node), false);
            // (it may have said so when it led before)
            store::drop_small(&gone);
            r.stored = stored.clone();
            let mut dos = device.lead(stored, at);
            dos.push(Do::SaveBase);
            ((), dos)
        });
        self.take_notes();
    }

    /// Another tab took the lead from this one, which was asleep. It waits for its turn again.
    fn wait_again(self) {
        let _ = self.change(|inner, at| {
            let Inner { server: Server::Remote(r), device, .. } = inner else { return ((), Vec::new()) };
            let name = r.key("writer");
            let Some(seat) = r.seat.as_mut() else { return ((), Vec::new()) };
            seat.signed = false;
            if let Some(ask) = ask(self, name, false) {
                seat.ask = ask;
            }
            if device.leads() {
                r.step_back(self, device, at);
            }
            ((), Vec::new())
        });
    }

    /// The tab that leads takes in what the others left. A note goes only once the outbox that holds it is on the device.
    pub(super) fn take_notes(self) {
        let taken = self.change(|inner, at| {
            let Inner { server: Server::Remote(r), device, .. } = inner else { return (Vec::new(), Vec::new()) };
            if !device.leads() {
                return (Vec::new(), Vec::new());
            }
            let (keys, notes): (Vec<String>, Vec<Untold>) = r.notes().into_iter().unzip();
            (keys, notes.iter().flat_map(|note| device.take(note, at)).collect())
        });
        if store::outbox_safe() {
            taken.unwrap_or_default().iter().for_each(|key| store::drop_small(key));
        }
    }

    /// Another tab wrote something to the device (or took it off).
    fn stored_elsewhere(self, key: Option<String>, text: Option<String>) {
        // (no key: everything was taken off)
        let Some(names) = self.peek_remote(|r| (r.key("out"), r.key("who"), r.key("no"), format!("{}/", r.key("note")))) else { return };
        let (out, who, no, notes) = names;
        let Some(key) = key else { return self.stop() };
        if text.is_none() && (key == out || key == who) {
            return self.stop();
        }
        if key == out {
            let Some(text) = text else { return };
            let Ok(stored) = serde_json::from_str::<StoredOutbox>(&text) else { return };
            let _ = self.change(|inner, at| {
                if !inner.device.leads() {
                    inner.device.mirror(stored, at);
                    return ((), Vec::new());
                }
                // the last word of the tab that led before arrives after the lock did: nothing in it is lost
                ((), inner.device.take(&stored.into(), at))
            });
        } else if key == no {
            if let Some((_, refused)) = text.and_then(|t| serde_json::from_str::<(u64, Option<Reason>)>(&t).ok()) {
                self.tell(vec![refused.map_or(Heard::Later, Heard::No)]);
            }
        } else if let Some(note) = key.strip_prefix(&notes) {
            if text.is_some() {
                return self.take_notes();
            }
            INNER.with(|i| {
                let mut guard = i.borrow_mut();
                let Some(Inner { server: Server::Remote(r), device, .. }) = guard.as_mut() else { return };
                let Some(seat) = r.seat.as_mut() else { return };
                if let Some(n) = note.strip_prefix(&format!("{}-", seat.node)).and_then(|n| n.parse().ok()) {
                    seat.errands.taken(device, n);
                }
            });
        }
    }
}
