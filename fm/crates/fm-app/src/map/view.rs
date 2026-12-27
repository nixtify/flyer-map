//! The map on the screen. It owns no data: what it draws comes from the core and the interface state, and what a finger does goes back as a
//! tap (a point) or a stroke (a line of points).
use super::{
    bridge::{self, MlMap},
    layers, measure,
    paint::{Marked, Painted, Shown},
};
use crate::{
    app::state::{Camera, Ui},
    core::Core,
};
use fm_domain::{BlattId, EntityKind, Key};
use fm_field::{geo::Bounds, LngLat};
use leptos::{html, prelude::*, task::spawn_local};
use std::cell::RefCell;
use wasm_bindgen::{closure::Closure, JsCast};

pub(super) struct Held {
    pub(super) map: MlMap,
    pub(super) painted: Painted,
    sel: Marked,
    hint: Marked,
    /// The street pieces drawn over the others ([`layers::HINT`]).
    way: Vec<Key>,
    pub(super) note: Marked,
}

impl Held {
    /// The style is a new one: it holds nothing of what was told before.
    fn anew(&mut self) {
        self.painted = Painted::default();
        [&mut self.sel, &mut self.hint, &mut self.note].into_iter().for_each(Marked::forget);
    }

    /// Take the flags off the houses, and the drawn way off the map.
    fn unmark(&mut self) {
        for (marked, name) in [(&mut self.sel, "sel"), (&mut self.hint, "hint"), (&mut self.note, "note")] {
            marked.set(&self.map, &self.painted, name, Vec::new());
        }
        measure::feed(&self.map, layers::HINT, &layers::lines(&[]));
        self.way.clear();
    }
}

thread_local! {
    static MAP: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// Use the map. A call while it is in use (MapLibre answers some calls with an event at once, whose handler would come back here) does
/// nothing instead of breaking: the handlers of map events are run after the call that caused them (see [`listen`]).
pub(super) fn with<T>(f: impl FnOnce(&mut Held) -> T) -> Option<T> {
    MAP.with(|m| m.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Run `f` once the current call has returned.
fn later(f: impl FnOnce() + 'static) {
    wasm_bindgen_futures::spawn_local(async move { f() });
}

/// Metres per screen pixel where the map looks now.
pub fn view_scale() -> f64 {
    with(|h| {
        let v = bridge::view(&h.map).to_vec();
        crate::app::tools::metres_per_px(v[1], v[2])
    })
    .unwrap_or(1.0)
}

pub(super) fn colors(dark: bool) -> &'static layers::Colors {
    if dark {
        &layers::DARK
    } else {
        &layers::LIGHT
    }
}

fn install(map: &MlMap, dark: bool) {
    for (id, spec) in layers::sources() {
        let _ = bridge::add_source(map, id, &spec.to_string());
    }
    for layer in layers::layers(colors(dark)) {
        let _ = bridge::add_layer(map, &layer.to_string());
    }
}

fn listen(map: &MlMap, name: &str, f: impl FnMut() + 'static) {
    let f = std::rc::Rc::new(std::cell::RefCell::new(f));
    let c = Closure::<dyn FnMut()>::new(move || {
        let f = f.clone();
        later(move || (f.borrow_mut())());
    });
    bridge::on(map, name, c.as_ref().unchecked_ref());
    c.forget();
}

/// The part of the world on the screen.
fn on_screen(map: &MlMap) -> Bounds {
    let size = bridge::size(map).to_vec();
    let (w, h) = (size[0], size[1]);
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| {
        let p = bridge::unproject(map, x, y).to_vec();
        [p[0], p[1]]
    });
    Bounds::of(&corners)
}

/// The streets of the made-up place around what is on screen (the base map of the try-out mode).
fn base_streets(map: &MlMap) {
    if bridge::view(map).get_index(2) < 12.5 {
        bridge::set_data(map, layers::BASE, &layers::lines(&[]));
        return;
    }
    let b = on_screen(map);
    bridge::set_data(map, layers::BASE, &layers::lines(&fm_maps::made_up::streets([b.min[1], b.min[0], b.max[1], b.max[0]])));
}

#[component]
pub fn MapView(core: Core, ui: Ui, #[prop(into)] on_tap: Callback<(LngLat, f64)>, #[prop(into)] on_stroke: Callback<Vec<LngLat>>) -> impl IntoView {
    let host = NodeRef::<html::Div>::new();
    let epoch = RwSignal::new(0u32);
    let stroke = ui.stroke;
    // what of the world is on the screen (told when the map has come to rest)
    let screen = RwSignal::new(None::<super::city::Screen>);
    let dark = Memo::new(move |_| ui.dark.get());
    // a real Aktion has the real map under it; the try-out its made-up streets (decided once: the map lives as long as the Aktion is open)
    let real = core.is_remote();

    Effect::new(move |_| {
        let Some(el) = host.get() else { return };
        let el: web_sys::HtmlElement = el.unchecked_into();
        spawn_local(async move {
            if bridge::load().await.is_err() {
                ui.say("Die Karte konnte nicht geladen werden.");
                return;
            }
            // (the Aktion was left while the map was loading)
            if host.try_get_untracked().flatten().is_none() {
                return;
            }
            let d = dark.get_untracked();
            let made = crate::diag::now();
            // where the map of this Aktion was, before its screens were made anew
            let [lng, lat, zoom, bearing] = ui.entry.get_value().view.unwrap_or([13.006, 51.2015, 15.4, 0.0]);
            let Ok(map) = bridge::create(&el, &layers::style(colors(d)), lng, lat, zoom, bearing) else { return };
            super::watch::faults(&map, made);
            listen(&map, "style.load", move || {
                with(|h| {
                    install(&h.map, dark.get_untracked());
                    h.anew();
                    if !real {
                        base_streets(&h.map);
                    }
                });
                epoch.update(|e| *e += 1);
                screen.set(with(|h| (on_screen(&h.map), bridge::view(&h.map).get_index(2))));
            });
            listen(&map, "moveend", move || {
                if !real {
                    with(|h| base_streets(&h.map));
                }
                screen.set(with(|h| (on_screen(&h.map), bridge::view(&h.map).get_index(2))));
            });
            // a finger drags the map: the bars step back, and an unfolded bar folds (the map is what the person turned to)
            listen(&map, "dragstart", move || {
                ui.gesture.set(true);
                ui.pick(None);
                crate::app::locate::moved(ui);
            });
            listen(&map, "dragend", move || ui.gesture.set(false));
            // turned away from north (two fingers, or a right drag): the compass comes; back north it goes
            listen(&map, "rotate", move || {
                if let Some(b) = with(|h| bridge::view(&h.map).get_index(3)) {
                    let turned = b.abs() > 0.5;
                    if ui.rotated.get_untracked() != turned {
                        ui.rotated.set(turned);
                    }
                }
            });
            let tap = Closure::<dyn FnMut(f64, f64)>::new(move |x: f64, y: f64| {
                measure::tapped();
                let point = with(|h| {
                    let p = bridge::unproject(&h.map, x, y).to_vec();
                    let v = bridge::view(&h.map).to_vec();
                    ([p[0], p[1]], crate::app::tools::metres_per_px(p[1], v[2]))
                });
                if let Some(point) = point {
                    later(move || {
                        on_tap.try_run(point);
                    });
                }
            });
            measure::follow(&map);
            bridge::on(&map, "click", tap.as_ref().unchecked_ref());
            tap.forget();
            super::strokes::wire(&map, ui, on_stroke);
            MAP.with(|m| {
                *m.borrow_mut() =
                    Some(Held { map, painted: Painted::default(), sel: Marked::default(), hint: Marked::default(), way: Vec::new(), note: Marked::default() })
            });
        });
    });

    // the scheme changed: a new style, then everything again
    Effect::new(move |first: Option<()>| {
        let d = dark.get();
        if first.is_some() {
            with(|h| bridge::set_style(&h.map, &layers::style(colors(d))));
        }
    });

    // the Gebiete whose houses are shown besides those of the one worked in
    let city = super::city::follow(core, ui, screen);
    // (and the one whose Läufe are shown, wherever the person works)
    let of_laeufe = Memo::new(move |_| {
        core.rev.track();
        ui.laeufe.get().map(|l| l.blatt.gebiet).filter(|g| core.ground(g).is_some())
    });
    let city = Signal::derive(move || {
        let (mut all, more) = (city.get(), of_laeufe.get());
        all.extend(more.filter(|g| !city.with(|all| all.contains(g))));
        all
    });
    super::areas::follow(core, ui, epoch, city);

    // the houses and streets on the map and their colours, those of the Gebiet being worked in and of the others that are shown: every change
    // the device knows of
    // counts the times another Gebiet was worked in, or its houses were put on anew: what marks single houses follows it
    let drawn = RwSignal::new(0u32);
    Effect::new(move |last: Option<u32>| {
        let style = epoch.get();
        // the pieces of the Gebiet may arrive later (from KV, or the background thread a moment slower than the finger): `rev` moves then
        core.rev.track();
        let work = ui.working.get().and_then(|g| Some((BlattId::own(&g), core.ground(&g)?)));
        // (one whose houses are not here any more is asked for by `city`, a few at a time)
        let others = city.with(|all| {
            let here = all.iter().filter(|g| core.has_ground(g));
            here.filter_map(|g| Some((BlattId::own(g), core.ground(g)?))).collect::<Vec<Shown>>()
        });
        let anew = with(|h| {
            let worked = work.as_ref().map(|(_, ground)| ground.clone());
            let moved = !h.painted.works_in(worked.as_ref());
            if moved {
                h.unmark();
                h.painted.work_in(worked);
            }
            let others = others.into_iter().filter(|(blatt, _)| work.as_ref().is_none_or(|(own, _)| own != blatt)).collect::<Vec<_>>();
            core.peek(|i| measure::painted(h.painted.show(&h.map, work.into_iter().chain(others).collect(), &i.device)));
            moved
        });
        if anew == Some(true) || (anew.is_some() && last != Some(style)) {
            drawn.update(|d| *d += 1);
        }
        style
    });

    super::laeufe::follow(core, ui, epoch);

    // "Nur Straßen mit Häusern" (P10): streets without houses are not drawn either
    let houses_only = Memo::new(move |_| ui.marking.with(|m| m.houses_only));
    Effect::new(move |_| {
        epoch.track();
        let filter = layers::street_filter(houses_only.get());
        with(|h| bridge::set_filter(&h.map, layers::STREETS_LINE, &filter));
    });

    // the house of the open sheet, and what a Strecke or a stroke of Wischen would set (again after the houses were put on anew)
    Effect::new(move |_| {
        epoch.track();
        drawn.track();
        let sel: Vec<_> = ui.selected.get().into_iter().collect();
        // Wischen shows what the stroke takes while the finger is still on it (as in v5); else the Strecke being put together
        let line = stroke.get();
        let hint = if ui.hand() == crate::app::state::Tool::Brush && !line.is_empty() {
            crate::app::actions::stroke_keys(core, ui, &line, view_scale())
        } else {
            crate::app::walk::plan(core, ui).shown
        };
        // the houses light up by their flag, the street pieces are drawn over the others
        let (houses, way): (Vec<_>, Vec<_>) = hint.into_iter().partition(|k| k.kind() == Some(EntityKind::House));
        with(|h| {
            h.sel.set(&h.map, &h.painted, "sel", sel);
            h.hint.set(&h.map, &h.painted, "hint", houses);
            if h.way != way {
                let lit: std::collections::HashSet<_> = way.iter().collect();
                let ground = ui.working.get_untracked().and_then(|g| core.ground(&g));
                let shown = ground.map(|g| layers::way(&g.field, |key| lit.contains(key)));
                measure::feed(&h.map, layers::HINT, &shown.unwrap_or_else(|| layers::lines(&[])));
                h.way = way;
            }
        });
    });

    // a drawing or a stroke in progress; the street map under ours
    super::ink::follow(ui, stroke, epoch);
    if real {
        super::basemap::follow(ui, dark, epoch);
    }
    super::watch::notes(core, ui, drawn);

    // where the device is
    Effect::new(move |_| {
        epoch.track();
        let fix = ui.me.get();
        with(|h| measure::feed(&h.map, layers::ME, &layers::me(fix)));
    });

    // the map goes with its Aktion: the next one would otherwise be asked to move a map that is no longer on the screen
    // (a finger still on it is told no more: what it had begun is over)
    on_cleanup(move || {
        ui.stroke.set(Vec::new());
        ui.gesture.set(false);
        if let Some(held) = MAP.with(|m| m.borrow_mut().take()) {
            // (the Aktion goes on: the next map starts where this one was)
            if core.running.get_untracked() {
                if let Ok(view) = <[f64; 4]>::try_from(bridge::view(&held.map).to_vec()) {
                    ui.entry.update_value(|e| e.view = Some(view));
                }
            }
            bridge::remove(&held.map);
        }
    });

    Effect::new(move |_| {
        epoch.track();
        let Some(cam) = ui.camera.get() else { return };
        if with(|_| ()).is_none() {
            return;
        }
        // keep what is shown clear of the bars, the rail, the list panel and a sheet
        let (form, list, sheet, busy) = (ui.form.get_untracked(), untrack(|| ui.list_shown()), ui.sheet_open(), ui.working.with_untracked(Option::is_some));
        // (the timeline under the map takes half of the screen, see `.verlauf-karte`)
        let half = ui.place.with_untracked(|p| matches!(p, Some(crate::app::state::Place::VerlaufKarte(_))));
        let (left, right, bottom) = match form {
            crate::app::state::Form::Phone => (
                16.0,
                16.0,
                if half {
                    with(|h| bridge::size(&h.map).get_index(1)).map_or(400.0, |height| height * 0.5 + 24.0)
                } else if sheet {
                    400.0
                } else if busy {
                    88.0
                } else {
                    150.0
                },
            ),
            _ => (
                if list { 96.0 + 392.0 } else { 120.0 },
                if untrack(|| ui.spread()) {
                    840.0
                } else if sheet {
                    440.0
                } else {
                    80.0
                },
                if busy { 96.0 } else { 60.0 },
            ),
        };
        with(|h| match cam {
            Camera::Fit([w, s, e, n]) => bridge::fit(&h.map, w, s, e, n, 150.0, right, bottom, left, true),
            Camera::ZoomIn => bridge::zoom_by(&h.map, 1.0),
            Camera::ZoomOut => bridge::zoom_by(&h.map, -1.0),
            Camera::North => bridge::reset_north(&h.map),
            // close enough to see houses, never further out than the person had it
            Camera::Center([lng, lat]) => bridge::fly_to(&h.map, lng, lat, bridge::view(&h.map).get_index(2).max(16.5)),
        });
        ui.camera.set(None);
    });

    view! { <div class="map" node_ref=host></div> }
}
