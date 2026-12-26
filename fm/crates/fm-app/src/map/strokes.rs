//! The gestures of the stroke tools on the map (Wischen, Lasso).
use super::{
    bridge::{self, MlMap},
    view::with,
};
use crate::app::state::Ui;
use fm_field::LngLat;
use leptos::prelude::*;
use std::{cell::Cell, rc::Rc, time::Duration};
use wasm_bindgen::{closure::Closure, JsCast};

/// How long a finger or the mouse rests before a drawing tool takes it (as in v5), and how far it may move meanwhile (px).
const HOLD_MS: u64 = 170;
const HOLD_SLOP_PX: f64 = 6.0;

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    /// Down, and not yet known whether for the map or for the tool.
    Waiting,
    Drawing,
    /// It moved before the rest ran out, or a second finger came: the map has it until it lifts.
    Map,
}

/// What is on the map: one finger, the mouse or a pen.
#[derive(Default)]
struct Hand {
    phase: Cell<Phase>,
    start: Cell<(f64, f64)>,
    /// Counts what was put down, so that a rest that was waited for is not taken for the next one.
    turn: Cell<u32>,
    /// It comes as touch events (a pen on a tablet comes as both: then the touch counts).
    touch: Cell<bool>,
    /// The mouse has just drawn: the click the browser makes of it is none.
    drew: Cell<bool>,
}

/// One finger, the mouse or a pen draws a stroke while a stroke tool is in the hand, and moves the map too: what moves at once moves the map, as
/// without a tool; what rests a moment (`HOLD_MS`, within `HOLD_SLOP_PX`) is taken by the tool, shown by a ring, and draws until it lifts. A second
/// finger hands everything back to the map (pan, pinch, rotate).
///
/// A finger comes as touch events: on a phone the browser ends the pointer of a touch after its first move (`pointercancel`) and only the
/// touch events go on, so a stroke made of pointer events stopped at its first point (FEATURES.md, found on the owner's phone 2026-11-29).
/// Mouse and pen come as pointer events.
pub fn wire(map: &MlMap, ui: Ui, on_stroke: Callback<Vec<LngLat>>) {
    let (canvas, stroke) = (bridge::canvas(map), ui.stroke);
    let active = move || ui.tool.get_untracked().strokes() && ui.drawing.with_untracked(Option::is_none);
    let at = move |x: f64, y: f64| -> Option<LngLat> {
        with(|h| {
            let rect = bridge::canvas(&h.map).get_bounding_client_rect();
            let p = bridge::unproject(&h.map, x - rect.left(), y - rect.top()).to_vec();
            [p[0], p[1]]
        })
    };
    let begin = move |x: f64, y: f64| {
        if let Some(p) = at(x, y) {
            stroke.set(vec![p]);
        }
    };
    let extend = move |x: f64, y: f64| {
        if stroke.with_untracked(Vec::is_empty) {
            return;
        }
        if let Some(p) = at(x, y) {
            stroke.update(|s| s.push(p));
        }
        // a few points in, it is a stroke and not a tap: the bars step back
        if !ui.gesture.get_untracked() && stroke.with_untracked(Vec::len) >= 3 {
            ui.gesture.set(true);
        }
    };
    let finish = move || {
        if ui.gesture.get_untracked() {
            ui.gesture.set(false);
        }
        let line = stroke.get_untracked();
        stroke.set(Vec::new());
        if line.len() >= 2 {
            // (not when the Aktion was left with the finger on the map)
            on_stroke.try_run(line);
        }
    };
    let drop_stroke = move || {
        stroke.set(Vec::new());
        if ui.gesture.get_untracked() {
            ui.gesture.set(false);
        }
    };

    let hand = Rc::new(Hand::default());
    // lifted, or taken away: the map moves again, and the stroke counts if it was finished
    let up = {
        let hand = hand.clone();
        move |next: Phase, finished: bool| {
            if hand.phase.replace(next) != Phase::Drawing {
                return;
            }
            with(|h| bridge::one_moves(&h.map, true));
            if finished {
                // (a finger that has drawn makes no click)
                hand.drew.set(!hand.touch.get() && stroke.with_untracked(Vec::len) >= 2);
                finish();
            } else {
                drop_stroke();
            }
        }
    };
    // put down on the map with a stroke tool: from here the rest is waited for
    let down = {
        let (hand, up) = (hand.clone(), up.clone());
        move |at: (f64, f64), touch: bool| {
            // (one that still draws and was never seen to lift is over)
            up(Phase::Idle, false);
            hand.start.set(at);
            hand.touch.set(touch);
            hand.phase.set(Phase::Waiting);
            hand.turn.set(hand.turn.get().wrapping_add(1));
            let (hand, mine) = (hand.clone(), hand.turn.get());
            let rested = move || {
                if hand.phase.get() != Phase::Waiting || hand.turn.get() != mine || !active() {
                    return;
                }
                hand.phase.set(Phase::Drawing);
                with(|h| {
                    bridge::one_moves(&h.map, false);
                    super::ink::arm(&h.map, at.0, at.1);
                });
                begin(at.0, at.1);
            };
            set_timeout(rested, Duration::from_millis(HOLD_MS));
        }
    };
    // moved: does it draw?
    let moved = {
        let hand = hand.clone();
        move |x: f64, y: f64| {
            let (sx, sy) = hand.start.get();
            if hand.phase.get() == Phase::Waiting && (x - sx).hypot(y - sy) >= HOLD_SLOP_PX {
                // it wants the map, whose pan was never switched off
                hand.phase.set(Phase::Map);
            }
            let draws = hand.phase.get() == Phase::Drawing;
            if draws {
                extend(x, y);
            }
            draws
        }
    };

    // mouse and pen
    let pdown = {
        let (hand, down, canvas) = (hand.clone(), down.clone(), canvas.clone());
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
            hand.drew.set(false);
            // (with Ctrl the mouse turns the map, with Shift it draws the frame to zoom to)
            if e.pointer_type() != "touch" && active() && e.button() == 0 && !e.ctrl_key() && !e.shift_key() {
                // let go beside the map or outside the window, it is let go all the same
                let _ = canvas.set_pointer_capture(e.pointer_id());
                down((f64::from(e.client_x()), f64::from(e.client_y())), false);
            }
        })
    };
    let pmove = {
        let (hand, moved) = (hand.clone(), moved.clone());
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
            if e.pointer_type() != "touch" && !hand.touch.get() {
                moved(f64::from(e.client_x()), f64::from(e.client_y()));
            }
        })
    };
    let pup = {
        let (hand, up) = (hand.clone(), up.clone());
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
            if e.pointer_type() != "touch" && !hand.touch.get() {
                up(Phase::Idle, e.type_() == "pointerup");
            }
        })
    };
    for (name, f) in [("pointerdown", &pdown), ("pointermove", &pmove), ("pointerup", &pup), ("pointercancel", &pup)] {
        let _ = canvas.add_event_listener_with_callback(name, f.as_ref().unchecked_ref());
    }
    // a loop that ends where it began is no tap on the Gebiet there (heard on the way down to the canvas, before the map hears it)
    let click = {
        let hand = hand.clone();
        Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            if hand.drew.replace(false) {
                e.stop_propagation();
            }
        })
    };
    let _ = canvas.add_event_listener_with_callback_and_bool("click", click.as_ref().unchecked_ref(), true);

    // fingers
    let tstart = {
        let (hand, up) = (hand.clone(), up.clone());
        Closure::<dyn FnMut(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
            let touches = e.touches();
            hand.touch.set(true);
            match touches.get(0) {
                Some(t) if touches.length() == 1 && active() => down((f64::from(t.client_x()), f64::from(t.client_y())), true),
                _ => up(Phase::Map, false),
            }
        })
    };
    let tmove = Closure::<dyn FnMut(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
        let Some(t) = e.touches().get(0) else { return };
        if moved(f64::from(t.client_x()), f64::from(t.client_y())) {
            // the finger draws: nothing else of the page moves with it
            e.prevent_default();
        }
    });
    let tend = Closure::<dyn FnMut(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
        if e.touches().length() == 0 {
            up(Phase::Idle, e.type_() == "touchend");
        }
    });
    let opts = web_sys::AddEventListenerOptions::new();
    opts.set_passive(false);
    for (name, f) in [("touchstart", &tstart), ("touchmove", &tmove), ("touchend", &tend), ("touchcancel", &tend)] {
        let _ = canvas.add_event_listener_with_callback_and_add_event_listener_options(name, f.as_ref().unchecked_ref(), &opts);
    }
    for c in [pdown, pmove, pup] {
        c.forget();
    }
    for c in [tstart, tmove, tend] {
        c.forget();
    }
    click.forget();
}
