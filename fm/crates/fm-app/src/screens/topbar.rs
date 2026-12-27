//! The top of the screen: the search bar, which is also where commands are given. At rest it says on a phone how far it is (`stand.rs`), on a
//! desktop who is signed in, with who is out now under it. Opened, it stays where it is: only the glass turns into the way back, and what was
//! found (`suche.rs`) stands under it, on a phone or tablet as a page over the whole screen.
use crate::{
    app::{
        actions,
        state::{Camera, Form, Place, StudioTab, Ui},
    },
    core::Core,
    model::search::Cmd,
    screens::{
        ausgang::Ausgang,
        live::{self, LiveStrip},
        marker,
        stand::Stand,
        suche::{Hits, Suche},
    },
    text::t,
    ui::*,
};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;

pub fn run_cmd(core: Core, ui: Ui, cmd: Cmd) {
    match cmd {
        Cmd::NewGebiet => {
            actions::stop_working(core, ui);
            ui.choosing.set(false);
            ui.to_map();
            ui.drawing.set(Some(Vec::new()));
        }
        // where one is at work, else the card of the marker asks which Gebiet
        Cmd::StartLauf => {
            let here = ui.working.get_untracked().filter(|g| marker::startable(core).contains(g));
            if let Some(gebiet) = here {
                return ui.enter(Place::StartLauf(gebiet));
            }
            actions::stop_working(core, ui);
            ui.to_map();
            marker::ask_start(core, ui);
        }
        Cmd::Gebiete => open_studio(core, ui, StudioTab::Gebiete),
        Cmd::Laeufe => open_studio(core, ui, StudioTab::Laeufe),
        Cmd::Team => open_studio(core, ui, StudioTab::Personen),
        Cmd::People => {
            open_studio(core, ui, StudioTab::Personen);
            crate::screens::access::open(ui);
        }
        Cmd::Join => ui.enter(Place::Join),
        Cmd::Progress => ui.enter(Place::Fortschritt),
        Cmd::Settings => ui.enter(Place::Settings),
        Cmd::Report => ui.enter(Place::MeldenBereich),
        Cmd::Idea => ui.enter(super::meldung::idea(core)),
        Cmd::Help => ui.enter(Place::Help),
        Cmd::Dark => ui.theme.set(Theme::Dark),
        Cmd::Light => ui.theme.set(Theme::Light),
        Cmd::ShowAll => {
            let rings: Vec<[f64; 2]> =
                core.peek(|i| i.device.world().gebiete.values().filter(|h| !h.deleted).flat_map(|h| h.value.ring.clone()).collect()).unwrap_or_default();
            let b = fm_field::geo::Bounds::of(&rings);
            if !b.is_empty() {
                ui.camera.set(Some(Camera::Fit([b.min[0], b.min[1], b.max[0], b.max[1]])));
            }
        }
        Cmd::Leave => actions::leave(core, ui),
    }
}

/// Open a list. On a phone it takes the place of whatever is open, marking too; on a desktop it stands beside it.
pub fn open_studio(core: Core, ui: Ui, tab: StudioTab) {
    if ui.form.get_untracked() == Form::Phone {
        ui.close();
        if ui.working.with_untracked(Option::is_some) {
            actions::stop_working(core, ui);
        }
    }
    ui.filter.set(String::new());
    ui.studio_tab.set(tab);
    ui.studio.set(true);
    if !untrack(|| ui.list_shown()) {
        // the feed stands in its place
        ui.close();
    }
}

/// Ctrl K and Cmd K open the search from everywhere it can be seen (on a phone or tablet a page or list lies over it).
fn shortcut(ui: Ui, field: NodeRef<leptos::html::Input>) {
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if !(e.ctrl_key() || e.meta_key()) || e.alt_key() || e.shift_key() || !e.key().eq_ignore_ascii_case("k") {
            return;
        }
        e.prevent_default();
        let covered = untrack(|| ui.covered() || ui.listed());
        if covered || document().query_selector(".dialog.open, dialog[open]").ok().flatten().is_some() {
            return;
        }
        ui.bare.set(false);
        ui.menu.set(false);
        ui.choosing.set(false);
        ui.pick(None);
        ui.searching.set(true);
        // (the bar may just be coming back onto the screen: a field that cannot be seen takes no focus)
        request_animation_frame(move || {
            // closed again within this frame: the focus would open it once more
            if let Some(field) = field.get_untracked().filter(|_| ui.searching.get_untracked()) {
                let _ = field.focus();
                field.select();
            }
        });
    });
    on_cleanup(move || keys.remove());
}

/// On a desktop a press beside the search closes it (on the map the tap itself does, and does nothing else: `actions::tap`).
fn close_beside(ui: Ui) {
    let press = window_event_listener(leptos::ev::pointerdown, move |e| {
        let inside = |el: web_sys::Element| el.closest(".top, .map").ok().flatten().is_some();
        let at = e.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok());
        if ui.searching.get_untracked() && ui.form.get_untracked() == Form::Desktop && !at.is_some_and(inside) {
            ui.searching.set(false);
        }
    });
    on_cleanup(move || press.remove());
}

#[component]
pub fn TopBar(core: Core, ui: Ui) -> impl IntoView {
    let phone = Signal::derive(move || ui.form.get() == Form::Phone);
    let open = ui.searching;
    let page = Signal::derive(move || open.get() && phone.get());
    let hits = Hits::new(core, ui);
    super::finding::remember_places(core, ui);
    let field = NodeRef::<leptos::html::Input>::new();
    let blur = move || {
        if let Some(field) = field.get_untracked() {
            let _ = field.blur();
        }
    };
    // however it closes: the field is empty and the keyboard goes
    Effect::new(move |_| {
        if !open.get() {
            ui.search.set(String::new());
            blur();
        }
    });
    shortcut(ui, field);
    close_beside(ui);
    let focus = move || {
        if let Some(field) = field.get_untracked() {
            let _ = field.focus();
        }
    };
    let runs = live::runs(core);
    let me = Memo::new(move |_| core.read(|i| i.device.me().principal.clone()).unwrap_or_default());
    let my_name = Memo::new(move |_| {
        let me = me.get();
        core.people(PeopleAsk::List).ok().and_then(|p| p.people.into_iter().find(|x| x.principal == me).map(|x| x.name)).unwrap_or_default()
    });
    view! {
        <div class="top" class:open=open>
            <div class="searchbar" class:open=open>
                // one button at one place: the glass, and while the search is open the way back
                <button
                    type="button"
                    class="search-lead state"
                    aria-label=move || if open.get() { t().suche_schliessen() } else { t().suche_oeffnen() }
                    // (the press would take the focus out of the field, and the keyboard of a phone with it)
                    on:mousedown=|e| e.prevent_default()
                    on:click=move |_| if open.get_untracked() { open.set(false) } else { focus() }
                >
                    <Show when=move || open.get() fallback=|| view! { <Icon name=IconName::Search /> }>
                        <Icon name=IconName::Back />
                    </Show>
                </button>
                <input
                    node_ref=field
                    type="search"
                    enterkeyhint="go"
                    autocomplete="off"
                    autocapitalize="off"
                    spellcheck="false"
                    placeholder=move || if phone.get() { t().suche_feld_kurz() } else { t().suche_feld() }
                    aria-label=t().suche_feld()
                    aria-controls="treffer"
                    aria-keyshortcuts="Control+K Meta+K"
                    aria-activedescendant=move || hits.chosen_id()
                    prop:value=move || ui.search.get()
                    on:focus=move |_| open.set(true)
                    on:input=move |e| {
                        open.set(true);
                        ui.search.set(event_target_value(&e))
                    }
                    on:keydown=move |e: leptos::ev::KeyboardEvent| match e.key().as_str() {
                        // (Enter that ends a word being put together is not one for the search)
                        "Enter" if !e.is_composing() => hits.enter(),
                        key @ ("ArrowDown" | "ArrowUp") => {
                            e.prevent_default();
                            hits.step(key == "ArrowDown");
                        }
                        "Escape" => open.set(false),
                        _ => {}
                    }
                />
                <Show
                    when=move || open.get()
                    fallback=move || {
                        view! {
                            <Ausgang ui=ui />
                            <Show when=move || !phone.get() fallback=move || view! { <Stand core=core ui=ui /> }>
                                <button type="button" class="avatar-btn state" aria-label=t().navigation_konto() title=t().navigation_konto() on:click=move |_| ui.enter(Place::Settings)>
                                    <Avatar name=my_name />
                                </button>
                            </Show>
                        }
                    }
                >
                    <Show when=move || !ui.search.with(String::is_empty)>
                        <span on:mousedown=|e| e.prevent_default()>
                            <IconButton
                                icon=IconName::Close
                                label=t().suche_leeren()
                                on_click=move |()| {
                                    ui.search.set(String::new());
                                    focus();
                                }
                            />
                        </span>
                    </Show>
                </Show>
            </div>
            <Show when=move || !open.get()>
                <crate::screens::making::MapStatus core=core ui=ui />
                <crate::screens::missing::Missing core=core ui=ui />
            </Show>
            <Show when=move || open.get() && !phone.get()>
                <div class="search-results">
                    <Suche hits=hits />
                </div>
            </Show>
            <LiveStrip core=core ui=ui runs=runs />
        </div>
        <Show when=move || page.get()>
            // reading on through the hits puts the keyboard away
            <div class="search-page" on:touchmove=move |_| blur()>
                <Suche hits=hits />
            </div>
        </Show>
    }
}
