//! The app once it runs, in the layout of its screen (`Form`): a phone or tablet has the map, the search bar on top, at the bottom the tiles as the
//! way to every place (each a page of its own, FEATURES.md N) and what can be done on the map; a desktop a navigation rail, a list panel that stays, the map,
//! and details in a column at the end. One sheet at a time, at the object it is about.
use super::{
    beitreten::{
        einladen::{Einladen, EinladenQr},
        JoinPage,
    },
    bench::{Bench, DrawBench},
    bilanz::{Auswertung, Fortschritt, Zeitleiste},
    controls::Rail,
    credit::Credit,
    forms::{SaveDrawing, StartLauf},
    gebiet::GebietSheet,
    help::Help,
    house::HouseSheet,
    install::Install,
    lauf_pflege::{LaufEdit, LaufRemove},
    marker::Marker,
    nav::NavRail,
    settings::Settings,
    studio::Section,
    topbar::TopBar,
};
use crate::{
    app::{
        actions,
        state::{Camera, Form, Place, Tool, Ui},
    },
    core::{snack_of, Core, Heard},
    map::MapView,
    model::uhr,
    platform::focus::{arrive, focus_back, Spot},
    text::t,
    ui::*,
};
use fm_domain::Status;
use leptos::prelude::*;

fn title(core: Core, place: &Place) -> String {
    match place {
        Place::Gebiet(g) | Place::StartLauf(g) => {
            let name = core.read(|i| i.device.world().gebiet(g).map(|x| x.name.clone())).flatten().unwrap_or_else(|| t().navigation_gebiet());
            if matches!(place, Place::StartLauf(_)) {
                t().navigation_lauf_in(name)
            } else {
                name
            }
        }
        Place::House(g, k) => {
            core.ground(g).and_then(|gr| gr.field.houses.iter().find(|h| &h.key == k).map(|h| gr.field.address(h))).unwrap_or_else(|| t().navigation_haus())
        }
        Place::LaufEdit(_) => t().lauf_pflege_titel(),
        Place::LaufRemove(_) => t().lauf_pflege_loeschen(),
        Place::Lauf(id) => core
            .read(|i| {
                let w = i.device.world();
                let l = w.laeufe.get(id)?;
                l.name.clone().or_else(|| w.gebiet(&l.blatt.gebiet).map(|g| t().navigation_lauf_in(&g.name)))
            })
            .flatten()
            .unwrap_or_else(|| t().navigation_lauf()),
        Place::Settings => t().navigation_einstellungen(),
        Place::Help => t().navigation_hilfe(),
        Place::Install => t().installieren_titel(),
        Place::Diagnose => t().navigation_diagnose(),
        Place::MeldenBereich => t().meldung_wo_hakt_es(),
        Place::MeldungenBereich => t().meldung_bereich(),
        Place::Melden => t().meldung_titel(),
        Place::MeldenLog => t().meldung_was_gesendet_wird(),
        Place::MeldungLog(_) => t().meldung_technische_logs(),
        Place::Meldungen => t().meldung_liste(),
        Place::Meldung(_) => t().meldung_eine(),
        Place::Notes(_) => t().navigation_hinweise(),
        Place::Gruppe(g, teil) => super::gruppe::title(core, g, teil),
        Place::Invite | Place::InviteQr => t().allgemein_einladen(),
        Place::Join => t().beitreten_titel(),
        Place::SaveDrawing => t().navigation_neues_gebiet(),
        Place::Fortschritt => t().bilanz_fortschritt(),
        Place::Verlauf(blatt) => {
            core.read(|i| i.device.world().gebiet(&blatt.gebiet).map(|g| g.name.clone())).flatten().unwrap_or_else(|| t().bilanz_verlauf())
        }
        Place::Auswertung => t().bilanz_auswertung(),
    }
}

/// What a place shows. A new one is a line here and one in [`title`]; its frame, the way back and the corner for its actions come from the shell.
fn body(core: Core, ui: Ui, place: Place) -> AnyView {
    match place {
        Place::Gebiet(g) => view! { <GebietSheet core=core ui=ui gebiet=g /> }.into_any(),
        Place::Lauf(l) => view! { <crate::screens::lauf::LaufSheet core=core ui=ui lauf=l /> }.into_any(),
        Place::LaufEdit(l) => view! { <LaufEdit core=core ui=ui lauf=l /> }.into_any(),
        Place::LaufRemove(l) => view! { <LaufRemove core=core ui=ui lauf=l /> }.into_any(),
        Place::House(g, k) => view! { <HouseSheet core=core ui=ui gebiet=g key=k /> }.into_any(),
        Place::Settings => view! { <Settings core=core ui=ui /> }.into_any(),
        Place::Help => view! { <Help core=core ui=ui /> }.into_any(),
        Place::Install => view! { <Install /> }.into_any(),
        Place::Diagnose => view! { <crate::screens::diag::Diagnose core=core ui=ui /> }.into_any(),
        Place::Melden => view! { <crate::screens::meldung::Melden core=core ui=ui /> }.into_any(),
        Place::MeldenBereich => view! { <crate::screens::meldung::MeldenBereich core=core ui=ui /> }.into_any(),
        Place::MeldungenBereich => view! { <crate::screens::meldung::MeldungenBereich core=core ui=ui /> }.into_any(),
        Place::MeldenLog => view! { <crate::screens::meldung::MeldenLog core=core ui=ui /> }.into_any(),
        Place::Meldungen => view! { <crate::screens::meldung::Meldungen core=core ui=ui /> }.into_any(),
        Place::Meldung(id) => view! { <crate::screens::meldung::Meldung core=core ui=ui id=id /> }.into_any(),
        Place::MeldungLog(id) => view! { <crate::screens::meldung::MeldungLog core=core ui=ui id=id /> }.into_any(),
        Place::Notes(g) => view! { <crate::screens::notes::NotesSheet core=core ui=ui gebiet=g /> }.into_any(),
        Place::Gruppe(g, teil) => view! { <crate::screens::gruppe::GruppeSheet core=core ui=ui gruppe=g teil=teil /> }.into_any(),
        Place::Invite => view! { <Einladen core=core ui=ui /> }.into_any(),
        Place::Join => view! { <JoinPage core=core ui=ui /> }.into_any(),
        Place::InviteQr => view! { <EinladenQr core=core ui=ui /> }.into_any(),
        Place::SaveDrawing => view! { <SaveDrawing core=core ui=ui /> }.into_any(),
        Place::StartLauf(g) => view! { <StartLauf core=core ui=ui gebiet=g /> }.into_any(),
        Place::Fortschritt => view! { <Fortschritt core=core ui=ui /> }.into_any(),
        Place::Verlauf(blatt) => view! { <Zeitleiste core=core ui=ui blatt=blatt /> }.into_any(),
        Place::Auswertung => view! { <Auswertung core=core /> }.into_any(),
    }
}

#[component]
pub fn Shell(core: Core, ui: Ui) -> impl IntoView {
    // a new outline of a Gebiet ends with the drawing (P4)
    crate::app::reshape::watch(ui);
    crate::app::inviting::watch(ui);
    crate::app::taken::watch(core, ui);
    // the screen stays on while marking, as long as that is wanted (P1, as v5)
    Effect::new(move |_| crate::platform::keep_awake(ui.awake.get() && ui.working.with(Option::is_some)));
    // diagnose mode (`?diag=1` or kept on): the readout on the map, and with `?diag=1` the panel once at the start (as v5)
    let diag_mode = crate::diag::mode();
    if web_sys::window().and_then(|w| w.location().search().ok()).is_some_and(|s| s.contains("diag=1")) {
        ui.show(Place::Diagnose);
    }
    crate::screens::meldung::asked_for(core, ui);
    // the device's clock: it sends on its beat, and the try-out server stores on its own
    let pulse = set_interval_with_handle(
        move || {
            core.pulse();
            let second = core.peek(|i| uhr::seconds(&i.device, crate::core::now())).flatten();
            if ui.second.get_untracked() != second {
                ui.second.set(second);
            }
        },
        std::time::Duration::from_millis(250),
    )
    .ok();
    on_cleanup(move || {
        if let Some(h) = pulse {
            h.clear();
        }
    });
    Effect::new(move |_| {
        if let Some((_, heard)) = core.heard.get() {
            // what went well is said quietly; a message is for what went wrong (FEATURES.md U9)
            match heard {
                Heard::Done(text) => ui.note(text),
                other => {
                    if other == Heard::Update {
                        crate::platform::worker::look();
                    }
                    ui.snack.set(Some(snack_of(&other)))
                }
            }
        }
    });
    // the first time the world is there: show all of it
    let shown = StoredValue::new(false);
    Effect::new(move |_| {
        if shown.get_value() {
            return;
        }
        let rings: Vec<[f64; 2]> =
            core.read(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
        let b = fm_field::geo::Bounds::of(&rings);
        if !b.is_empty() {
            shown.set_value(true);
            ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
            crate::app::actions::back_out(core, ui);
        }
    });
    // the keys of a desktop: Escape closes what is on top (and lets a Strecke go), Enter sets a Strecke; while working, 1 2 3 choose the status, A T W S L the tool, Ctrl+Z goes back
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        let typing = e
            .target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok())
            .is_some_and(|el| matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA"));
        let key = e.key();
        if key == "Escape" {
            // a field handles its own Escape (the search folds, a filter empties)
            if typing {
                return;
            }
            if ui.searching.get_untracked() {
                ui.searching.set(false);
                ui.search.set(String::new());
            } else if ui.menu.get_untracked() {
                ui.menu.set(false);
            } else if ui.choosing.get_untracked() {
                ui.choosing.set(false);
            } else if ui.picker.with_untracked(Option::is_some) {
                ui.pick(None);
            } else if ui.walk.with_untracked(|w| !w.is_empty()) && ui.place.with_untracked(Option::is_none) {
                ui.walk.set(Vec::new());
            } else if ui.drawing.with_untracked(Option::is_some) && ui.place.with_untracked(Option::is_none) {
                ui.drawing.set(None);
            } else if ui.place.with_untracked(Option::is_none) && ui.studio.get_untracked() && ui.form.get_untracked() == Form::Phone {
                ui.studio.set(false);
            } else if ui.bare.get_untracked() && ui.place.with_untracked(Option::is_none) {
                ui.bare.set(false);
            } else {
                ui.back();
            }
            return;
        }
        if typing || ui.working.with_untracked(Option::is_none) || e.alt_key() {
            return;
        }
        if (e.ctrl_key() || e.meta_key()) && key.eq_ignore_ascii_case("z") {
            e.prevent_default();
            actions::undo(core, ui);
            return;
        }
        if e.ctrl_key() || e.meta_key() {
            return;
        }
        // Enter sets a Strecke being put together
        if key == "Enter" && ui.walk.with_untracked(|w| !w.is_empty()) && ui.place.with_untracked(Option::is_none) {
            e.prevent_default();
            crate::app::walk::apply(core, ui);
            return;
        }
        let status = match key.as_str() {
            "1" => Some(Status::Completed),
            "2" => Some(Status::Later),
            "3" => Some(Status::NotDeliverable),
            "4" => Some(Status::Open),
            _ => None,
        };
        if let Some(s) = status {
            ui.paint.set(s);
            if ui.tool.get_untracked() == Tool::Look {
                ui.tool.set(Tool::Tap);
            }
            ui.pick(None);
            return;
        }
        let tool = match key.to_ascii_lowercase().as_str() {
            "a" => Some(Tool::Look),
            "t" => Some(Tool::Tap),
            "w" => Some(Tool::Brush),
            "s" => Some(Tool::Walk),
            "l" => Some(Tool::Lasso),
            _ => None,
        };
        if let Some(t) = tool {
            ui.tool.set(t);
            ui.walk.set(Vec::new());
            ui.pick(None);
        }
    });
    on_cleanup(move || keys.remove());

    let on_tap = move |(at, m): ([f64; 2], f64)| actions::tap(core, ui, at, m);
    let on_stroke = move |line: Vec<[f64; 2]>| {
        let m = crate::map::view_scale();
        actions::stroke(core, ui, line, m);
    };
    let open = Signal::derive(move || ui.place.with(Option::is_some));
    let sheet_side = Signal::derive(move || ui.wide.get());
    let phone = Signal::derive(move || ui.form.get() == Form::Phone);
    // the tiles fold as soon as something else has the screen, whoever opened it
    Effect::new(move |_| {
        if ui.elsewhere() {
            ui.menu.set(false);
        }
    });
    let sheet_was = StoredValue::new(false);
    // on a phone a list is a page over the map
    let listed = Memo::new(move |_| phone.get() && ui.studio.get() && !ui.busy());
    // where the keyboard was before a place opened: there it goes on when the place is gone
    let came_from = StoredValue::new_local(None);
    // and where it was on the map: there it goes on when a list is gone too
    let on_map = StoredValue::new_local(None);
    let spot = |e: leptos::ev::FocusEvent| e.target().and_then(|t| wasm_bindgen::JsCast::dyn_into(t).ok()).map(Spot::new);
    let remember = move |e: leptos::ev::FocusEvent| came_from.set_value(spot(e));
    let remember_on_map = move |e: leptos::ev::FocusEvent| {
        let spot = spot(e);
        on_map.set_value(spot.clone());
        came_from.set_value(spot);
    };
    Effect::new(move |_| {
        if ui.place.with(Option::is_some) {
            arrive(ui.starts_at());
        }
    });
    Effect::new(move |was: Option<bool>| {
        let open = open.get();
        if was == Some(true) && !open {
            if let Some(spot) = came_from.get_value() {
                focus_back(spot);
            }
        }
        open
    });
    Effect::new(move |was: Option<bool>| {
        let listed = listed.get();
        if was == Some(true) && !listed && !ui.covered() {
            if let Some(spot) = on_map.get_value() {
                focus_back(spot);
            }
        }
        listed
    });
    view! {
        <div
            // each class switched by itself: a `class=` that changes with the layout would wipe out the others
            class="shell"
            class:phone=phone
            class:desktop=move || !phone.get()
            class:with-list=move || ui.list_shown() && !phone.get()
            class:with-sheet=move || open.get() && !phone.get()
            class:spread=move || ui.spread()
            class:working=move || ui.working.with(Option::is_some)
            class:left-hand=move || ui.left_hand.get()
            class:bare=move || ui.bare.get()
            inert=move || ui.covered() || listed.get() && !open.get()
            on:focusin=remember_on_map
            class:moving=move || ui.gesture.get() && ui.working.with(Option::is_none)
        >
            <MapView core=core ui=ui on_tap=on_tap on_stroke=on_stroke />
            <Show when=move || !phone.get()>
                <NavRail ui=ui />
                <Show when=move || ui.list_shown()>
                    <aside class="panel" aria-label=t().navigation_liste()>
                        <Section core=core ui=ui />
                    </aside>
                </Show>
            </Show>
            <TopBar core=core ui=ui />
            <Rail core=core ui=ui />
            <Credit core=core ui=ui />
            {move || {
                if ui.drawing.with(Option::is_some) {
                    view! { <DrawBench core=core ui=ui /> }.into_any()
                } else if ui.working.with(Option::is_some) {
                    view! { <Bench core=core ui=ui /> }.into_any()
                } else {
                    view! { <Marker core=core ui=ui /> }.into_any()
                }
            }}
        </div>
        <Show when=move || listed.get()>
            // under an open place it waits as it is, scrolled where it was; a house is looked at on the map, so there it steps aside
            <div class="under" inert=move || open.get() class:aside=move || open.get() && !ui.covered() on:focusin=remember>
                <Section core=core ui=ui />
            </div>
        </Show>
        {move || {
            let Some(place) = ui.place.get() else {
                // only a sheet that was open folds away: one put in anew would slide out of the screen, empty
                if !sheet_was.get_value() {
                    return ().into_any();
                }
                sheet_was.set_value(false);
                return view! { <Sheet open=false title="" on_close=move |()| ui.close() side=sheet_side.get() end=true>""</Sheet> }.into_any();
            };
            let heading = Signal::derive({
                let place = place.clone();
                move || title(core, &place)
            });
            let side = sheet_side.get();
            // a house is looked at on the map: a sheet leaves it in view. Everything else has the whole screen of a phone
            sheet_was.set_value(side || matches!(place, Place::House(..)));
            if !side && !matches!(place, Place::House(..)) {
                return view! { <Page title=heading on_back=move |()| ui.back()>{body(core, ui, place)}</Page> }.into_any();
            }
            let body = body(core, ui, place);
            if ui.trail.with(Vec::is_empty) {
                view! { <Sheet open=true title=heading on_close=move |()| ui.close() side=side end=true>{body}</Sheet> }.into_any()
            } else {
                view! { <Sheet open=true title=heading on_close=move |()| ui.close() on_back=move |()| ui.back() side=side end=true>{body}</Sheet> }.into_any()
            }
        }}
        <Snackbar snack=ui.snack on_failed=crate::screens::meldung::on_failed(core, ui) />
        <Note noted=ui.noted />
        {diag_mode.then(|| view! { <crate::screens::diag::Readout core=core ui=ui /> })}
    }
}
