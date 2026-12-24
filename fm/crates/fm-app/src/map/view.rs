//! The map on the screen. It owns no data: what it draws comes from the core and the interface state, and what a finger does goes back as a
//! tap (a point) or a stroke (a line of points).
use super::{
    bridge::{self, MlMap},
    layers, measure,
    paint::{Marked, Painted},
};
use crate::{
    app::state::{Camera, Ui},
    core::Core,
};
use fm_domain::{BlattId, EntityKind, Key};
use fm_field::LngLat;
use leptos::{html, prelude::*, task::spawn_local};
use std::cell::RefCell;
use wasm_bindgen::{closure::Closure, JsCast};

pub(super) struct Held {
    pub(super) map: MlMap,
    painted: Painted,
    sel: Marked,
    hint: Marked,
    /// The street pieces drawn over the others ([`layers::HINT`]).
    way: Vec<Key>,
    pub(super) note: Marked,
}

impl Held {
    /// The marked houses of a style or field that is gone.
    fn forget_marked(&mut self) {
        [&mut self.sel, &mut self.hint, &mut self.note].into_iter().for_each(Marked::forget);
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

fn colors(dark: bool) -> &'static layers::Colors {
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

/// The streets of the made-up place around what is on screen (the base map of the try-out mode).
fn base_streets(map: &MlMap) {
    let size = bridge::size(map).to_vec();
    let (w, h) = (size[0], size[1]);
    let zoom = bridge::view(map).get_index(2);
    if zoom < 12.5 {
        bridge::set_data(map, layers::BASE, &layers::lines(&[]));
        return;
    }
    let corners: Vec<[f64; 2]> = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
        .iter()
        .map(|(x, y)| {
            let p = bridge::unproject(map, *x, *y).to_vec();
            [p[0], p[1]]
        })
        .collect();
    let b = fm_field::geo::Bounds::of(&corners);
    bridge::set_data(map, layers::BASE, &layers::lines(&fm_maps::made_up::streets([b.min[1], b.min[0], b.max[1], b.max[0]])));
}

#[component]
pub fn MapView(core: Core, ui: Ui, #[prop(into)] on_tap: Callback<(LngLat, f64)>, #[prop(into)] on_stroke: Callback<Vec<LngLat>>) -> impl IntoView {
    let host = NodeRef::<html::Div>::new();
    let epoch = RwSignal::new(0u32);
    let stroke = ui.stroke;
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
            let Ok(map) = bridge::create(&el, &layers::style(colors(d)), 13.006, 51.2015, 15.4) else { return };
            super::watch::faults(&map, made);
            listen(&map, "style.load", move || {
                with(|h| {
                    install(&h.map, dark.get_untracked());
                    h.painted.forget();
                    h.forget_marked();
                    if !real {
                        base_streets(&h.map);
                    }
                });
                epoch.update(|e| *e += 1);
            });
            listen(&map, "moveend", move || {
                if !real {
                    with(|h| base_streets(&h.map));
                }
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

    // the Gebiete: the map gets them when they changed (or the style is new), not with every mark
    let areas = Memo::new(move |_| {
        let working = ui.working.get();
        core.read(|i| layers::areas(i.device.world(), working.as_ref()))
    });
    Effect::new(move |_| {
        epoch.track();
        areas.with(|data| {
            if let Some(data) = data {
                with(|h| measure::feed(&h.map, layers::AREAS, data));
            }
        });
    });

    // the houses and streets of the Gebiet being worked in
    // which ground is there: it changes when the pieces of the Gebiet have arrived (from KV they come later), not with every mark
    // counts the times the houses were put on the map anew (which wipes their colours and marks): what paints on them follows it
    let drawn = RwSignal::new(0u32);
    let made = Memo::new(move |_| {
        core.rev.track();
        ui.working.get().and_then(|g| core.ground(&g).map(|gr| (g, std::rc::Rc::as_ptr(&gr) as usize)))
    });
    // "Nur Straßen mit Häusern" (P10): streets without houses are not drawn either
    let houses_only = Memo::new(move |_| ui.marking.with(|m| m.houses_only));
    Effect::new(move |_| {
        epoch.track();
        let hide_bare = houses_only.get();
        // read, not only tracked: a memo that is only tracked is never worked out and so never follows `rev`. Houses that arrived after
        // "Hier verteilen" (the background thread a moment slower than the finger) were then never drawn.
        let _ = made.get();
        let ground = ui.working.get().and_then(|g| core.ground(&g));
        let empty = fm_field::Field::default();
        let field = ground.as_ref().map(|g| &g.field).unwrap_or(&empty);
        with(|h| {
            h.painted.forget();
            bridge::clear_state(&h.map, layers::HOUSES);
            bridge::clear_state(&h.map, layers::DOTS);
            bridge::clear_state(&h.map, layers::STREETS);
            let bare = |i: usize| hide_bare && ground.as_ref().is_some_and(|g| g.index.bare(i as u32));
            measure::feed(&h.map, layers::STREETS, &layers::streets(field, bare));
            measure::feed(&h.map, layers::HINT, &layers::lines(&[]));
            h.way.clear();
            measure::feed(&h.map, layers::HOUSES, &layers::houses(field));
            measure::feed(&h.map, layers::DOTS, &layers::dots(field));
            h.forget_marked();
        });
        drawn.update(|d| *d += 1);
    });

    // the colours: every change the device knows of, and again whenever the houses were put on anew (in whichever order the two run)
    Effect::new(move |_| {
        epoch.track();
        drawn.track();
        let Some(g) = ui.working.get() else { return };
        let Some(ground) = core.ground(&g) else { return };
        let keys = ground.field.houses.iter().map(|h| h.key.clone()).chain(ground.field.streets.iter().map(|s| s.key.clone()));
        let blatt = BlattId::own(&g);
        let wanted: Vec<_> = core.read(|i| keys.map(|k| (k.clone(), i.device.status(&blatt, &k))).collect()).unwrap_or_default();
        with(|h| h.painted.paint(&h.map, wanted.into_iter())).inspect(|keys| measure::painted(*keys));
    });

    // the house of the open sheet, and what a Strecke or a stroke of Wischen would set (again after the houses were put on anew)
    Effect::new(move |_| {
        epoch.track();
        drawn.track();
        let sel: Vec<_> = ui.selected.get().into_iter().collect();
        // Wischen shows what the stroke takes while the finger is still on it (as in v5); else the Strecke being put together
        let line = stroke.get();
        let hint = if ui.tool.get() == crate::app::state::Tool::Brush && !line.is_empty() {
            crate::app::actions::stroke_keys(core, ui, &line, view_scale())
        } else {
            crate::app::walk::plan(core, ui).shown
        };
        // the houses light up by their flag, the street pieces are drawn over the others
        let (houses, way): (Vec<_>, Vec<_>) = hint.into_iter().partition(|k| k.kind() == Some(EntityKind::House));
        with(|h| {
            h.sel.set(&h.map, "sel", sel);
            h.hint.set(&h.map, "hint", houses);
            if h.way != way {
                let lit: std::collections::HashSet<_> = way.iter().collect();
                let ground = ui.working.get_untracked().and_then(|g| core.ground(&g));
                let shown = ground.map(|g| layers::streets(&g.field, |i| !lit.contains(&g.field.streets[i].key)));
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
            bridge::remove(&held.map);
        }
    });

    // one finger draws with Wischen and Lasso; otherwise it moves the map
    Effect::new(move |_| {
        epoch.track();
        let pan = !ui.tool.get().strokes() || ui.drawing.with(Option::is_some);
        with(|h| bridge::drag_pan(&h.map, pan));
    });

    Effect::new(move |_| {
        epoch.track();
        let Some(cam) = ui.camera.get() else { return };
        if with(|_| ()).is_none() {
            return;
        }
        // keep what is shown clear of the bars, the rail, the list panel and a sheet
        let (form, list, sheet, busy) =
            (ui.form.get_untracked(), ui.studio.get_untracked(), ui.place.with_untracked(Option::is_some), ui.working.with_untracked(Option::is_some));
        let (left, right, bottom) = match form {
            crate::app::state::Form::Phone => (
                16.0,
                16.0,
                if sheet {
                    400.0
                } else if busy {
                    88.0
                } else {
                    150.0
                },
            ),
            _ => (if list { 96.0 + 392.0 } else { 120.0 }, if sheet { 440.0 } else { 80.0 }, if busy { 96.0 } else { 60.0 }),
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
