//! What can be done on the map (FEATURES.md N5). On a phone a group in the corner: where I am, start a Lauf (or the clock of the own one),
//! mark. On a desktop the one button for marking. Marking and starting ask the same way: a small card opens over the button with what is
//! still open, first which Gebiet (only when there are several), then for marking how: with the Lauf under way ("Mitmachen"), a new Lauf
//! ("Lauf starten") or without one ("Ohne Lauf"). Then the bench takes the place of the buttons, and "Fertig" on it brings them back.
//!
//! Every offer is a hint from the rights the device knows; whether it holds is the server's to decide (`fm_domain::judge::may_join` for
//! being in a Lauf, the rules of `RunStart` for starting one).
mod card;
mod corner;
mod spots;

use crate::{
    app::{
        actions,
        state::{Form, Place, Ui},
    },
    core::Core,
    model::uhr,
    text::t,
    ui::*,
};
use fm_domain::{Action, GebietId};
use leptos::prelude::*;
use spots::{spots, Spot};

/// What the card asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Aim {
    Mark,
    Start,
}

/// The choice between a button and the map: what is wanted, and which Gebiet is taken already.
#[derive(Clone, Copy)]
struct Choosing {
    core: Core,
    ui: Ui,
    aim: RwSignal<Aim>,
    picked: RwSignal<Option<GebietId>>,
    find: RwSignal<String>,
    /// There is something to mark. (All the card shows is only worked out while it is open.)
    any: Memo<bool>,
    may_draw: Memo<bool>,
    /// A Lauf can be started somewhere.
    may_start: Memo<bool>,
}

impl Choosing {
    fn new(core: Core, ui: Ui) -> Choosing {
        let any = move |_: Option<&bool>| {
            core.read(|i| i.device.world().gebiete.values().any(|h| !h.deleted && i.device.may(Action::Mark, &h.value.id, crate::core::now()))).unwrap_or(false)
        };
        Choosing {
            core,
            ui,
            aim: RwSignal::new(Aim::Mark),
            picked: RwSignal::new(None),
            find: RwSignal::new(String::new()),
            any: Memo::new(any),
            may_draw: Memo::new(move |_| core.read(|i| crate::app::rights::may_draw(&i.device, crate::core::now())).unwrap_or(false)),
            may_start: Memo::new(move |_| spots::may_start(core)),
        }
    }

    /// The card is open and asks for this.
    fn asks(self, aim: Aim) -> bool {
        self.ui.choosing.get() && self.aim.get() == aim
    }

    /// A tap on a button: straight there when nothing is open, else the card at the first open question.
    fn press(self, aim: Aim) {
        if self.ui.choosing.get_untracked() && self.aim.get_untracked() == aim {
            self.ui.choosing.set(false);
            return;
        }
        // in a Lauf already: on with it, nothing is left to ask
        let own = |i: &crate::core::Inner| {
            uhr::own(&i.device).filter(|l| i.device.may(Action::Mark, &l.blatt.gebiet, crate::core::now())).map(|l| (l.blatt.gebiet.clone(), l.id.clone()))
        };
        if let Some((gebiet, lauf)) = (aim == Aim::Mark).then(|| self.core.peek(own).flatten()).flatten() {
            self.ui.choosing.set(false);
            return actions::go_out(self.core, self.ui, &gebiet, Some(lauf));
        }
        self.aim.set(aim);
        self.find.set(String::new());
        self.picked.set(None);
        let mut now = untrack(|| spots(self.core));
        now.retain(|s| aim == Aim::Mark || s.startable());
        match (now.as_slice(), aim) {
            // who may draw a new Gebiet has that to choose as well
            ([one], _) if aim == Aim::Start || !self.may_draw.get_untracked() => {
                self.take(one);
                self.ui.choosing.set(self.picked.with_untracked(Option::is_some));
            }
            _ => self.ui.choosing.set(true),
        }
    }

    /// This Gebiet: there, or on to how.
    fn take(self, spot: &Spot) {
        match self.aim.get_untracked() {
            Aim::Start => self.start(&spot.id),
            Aim::Mark if spot.has_choice() => self.picked.set(Some(spot.id.clone())),
            Aim::Mark => actions::go_out(self.core, self.ui, &spot.id, None),
        }
    }

    fn start(self, gebiet: &GebietId) {
        self.ui.choosing.set(false);
        self.ui.show(Place::StartLauf(gebiet.clone()));
    }
}

#[component]
pub fn Marker(core: Core, ui: Ui) -> impl IntoView {
    let choosing = Choosing::new(core, ui);
    let phone = move || ui.form.get() == Form::Phone;
    view! {
        <div class="workbar idle">
            <Show when=phone>
                <super::kacheln::Kacheln core=core ui=ui />
            </Show>
            <span class="grow"></span>
            <div class="marker" class:open=move || ui.choosing.get()>
                <card::Card choosing=choosing />
                <Show when=phone fallback=move || view! { <Button choosing=choosing /> }>
                    <corner::Corner choosing=choosing />
                </Show>
            </div>
        </div>
    }
}

/// The one button of a desktop.
#[component]
fn Button(choosing: Choosing) -> impl IntoView {
    let open = move || choosing.ui.choosing.get();
    view! {
        <Show when=move || choosing.any.get() || choosing.may_draw.get()>
            <button
                type="button"
                class="marker-btn state"
                aria-label=t().marker_markieren()
                title=t().marker_markieren()
                aria-haspopup="dialog"
                aria-expanded=move || open().to_string()
                on:click=move |_| choosing.press(Aim::Mark)
            >
                <Icon name=Signal::derive(move || if open() { IconName::Close } else { IconName::Tap }) />
            </button>
        </Show>
    }
}
