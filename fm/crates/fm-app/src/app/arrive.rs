//! An invitation that comes by a link (`…#code=…`): a link opened on this device, or one handed to the app while it is open. Who is signed in
//! is let in without another question, and a link to a Lauf leads right into it, marking.
//!
//! The way there has steps ([`Step`]), with the network in between. Each one that would take the person elsewhere looks first whether something
//! begun would be lost (`unsaved::any`): then it waits until that is done, or until the person says so.
use super::{
    actions,
    state::{Place, Ui},
    unsaved,
};
use crate::{
    core::{
        directory::{self, AktionRow, Me},
        Core,
    },
    platform,
    text::t,
    ui::Snack,
};
use fm_domain::{GebietId, LaufId, LaufStatus};
use leptos::prelude::*;
use std::time::Duration;

/// How long the Lauf of a link is waited for (ms): the Aktion is loading meanwhile. Later the person is busy with something else.
const WAIT_MS: f64 = 30_000.0;
/// While something begun holds the way up: is it done? (What is typed is known to the page only, nothing tells of it.)
const TRY: Duration = Duration::from_secs(1);

/// What is still to do on the way a link leads.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// Out of the try-out to the first screen: it knows whether somebody is signed in, and redeems the code.
    First { code: String },
    /// Into this Aktion, and there into the Lauf.
    Aktion { aktion: AktionRow, me: Me, lauf: Option<LaufId> },
    /// Out of the open Aktion to the list of all: joined, but for no single one.
    Choose,
    /// Into this Lauf of the open Aktion, as soon as this device knows it.
    Lauf { lauf: LaufId, since: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arriving {
    step: Step,
    /// The person was told that it waits for them.
    told: bool,
}

/// Take in the link the app was opened with, and every one that comes while it is open.
pub fn watch(core: Core, ui: Ui) {
    ui.invited.set(platform::linked_code());
    let _ = window_event_listener_untyped("hashchange", move |_| {
        if let Some(code) = platform::linked_code() {
            fm_diag::count("app.invited", 1);
            follow(core, ui, code);
        }
    });
    // in an Aktion: the link has done its part
    Effect::new(move |_| {
        if core.running.get() {
            ui.invited.set(None);
        }
    });
    // go on when something new is known, and look again and again while the way is held up
    let waiting = Memo::new(move |_| ui.arriving.with(Option::is_some));
    Effect::new(move |_| {
        if waiting.get() {
            core.rev.track();
            request_animation_frame(move || go(core, ui, false));
        }
    });
    Effect::new(move |_| {
        if waiting.get() {
            if let Ok(looking) = set_interval_with_handle(move || go(core, ui, false), TRY) {
                on_cleanup(move || looking.clear());
            }
        }
    });
}

/// A link while the app is open.
fn follow(core: Core, ui: Ui, code: String) {
    if !core.running.get_untracked() {
        ui.invited.set(Some(code));
    } else if core.is_remote() {
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(why) = redeem(core, ui, &code, "").await {
                ui.say(why);
            }
        });
    } else {
        set_out(core, ui, Step::First { code });
    }
}

/// Redeem the code and go where it leads. `Ok(false)`: joined, but it is for no single Aktion, the person chooses.
pub async fn redeem(core: Core, ui: Ui, code: &str, name: &str) -> Result<bool, String> {
    let joined = directory::redeem(code, name).await?;
    let Some(aktion) = joined.aktion else {
        ui.invited.set(None);
        return Ok(false);
    };
    set_out(core, ui, Step::Aktion { aktion, me: joined.me, lauf: joined.lauf });
    Ok(true)
}

/// Redeem a code typed or scanned inside the app (`Place::Join`), by who is signed in. Its page closes first, so that its own field does not count as
/// something begun; the way goes on from there (`watch`).
pub async fn redeem_inside(ui: Ui, code: &str) -> Result<(), String> {
    let joined = directory::redeem(code, "").await?;
    let step = match joined.aktion {
        Some(aktion) => Step::Aktion { aktion, me: joined.me, lauf: joined.lauf },
        None => Step::Choose,
    };
    if ui.place.with_untracked(|p| *p == Some(Place::Join)) {
        ui.back();
    }
    ui.arriving.set(Some(Arriving { step, told: false }));
    Ok(())
}

fn set_out(core: Core, ui: Ui, step: Step) {
    ui.arriving.set(Some(Arriving { step, told: false }));
    go(core, ui, false);
}

/// Take the next step, if it can be taken now. `wanted`: the person said so, whatever they had begun.
fn go(core: Core, ui: Ui, wanted: bool) {
    let Some(Arriving { step, told }) = ui.arriving.get_untracked() else { return };
    // (already in the Aktion: the server tells it about new rights by itself)
    let elsewhere = match &step {
        Step::First { .. } | Step::Choose => true,
        Step::Aktion { aktion, .. } => core.peek_remote(|r| r.aktion != aktion.id).unwrap_or(true),
        Step::Lauf { lauf, since } => match way(core, lauf) {
            Some(Way::In(_)) => true,
            Some(Way::Ended) => return give_up(ui, t().beitreten_lauf_vorbei()),
            None if crate::diag::now() - since > WAIT_MS => return give_up(ui, t().beitreten_lauf_fehlt()),
            None => return,
        },
    };
    if elsewhere && !wanted && core.running.get_untracked() && unsaved::any(core, ui) {
        if !told {
            ui.arriving.set(Some(Arriving { step, told: true }));
            let open = Callback::new(move |()| go(core, ui, true));
            ui.snack.set(Some(Snack { text: t().beitreten_wartet(), action: Some((t().beitreten_oeffnen(), open)) }));
        }
        return;
    }
    ui.arriving.set(None);
    // it waits no longer: neither does its message, whose button would do nothing now
    if told && ui.snack.with_untracked(|s| s.as_ref().is_some_and(|s| s.text == t().beitreten_wartet())) {
        ui.snack.set(None);
    }
    match step {
        Step::First { code } => {
            actions::leave(core, ui);
            ui.invited.set(Some(code));
        }
        Step::Choose => actions::leave(core, ui),
        Step::Aktion { aktion, me, lauf } => {
            if elsewhere {
                if core.running.get_untracked() {
                    actions::leave(core, ui);
                }
                core.join(aktion, me);
            }
            if let Some(lauf) = lauf {
                ui.arriving.set(Some(Arriving { step: Step::Lauf { lauf, since: crate::diag::now() }, told: false }));
                go(core, ui, wanted);
            } else if !elsewhere {
                // (nothing else is to be seen of it)
                ui.note(t().beitreten_dabei());
            }
        }
        Step::Lauf { lauf, .. } => {
            if let Some(Way::In(gebiet)) = way(core, &lauf) {
                actions::stop_drawing(ui);
                actions::go_out(core, ui, &gebiet, Some(lauf));
            }
        }
    }
}

fn give_up(ui: Ui, why: String) {
    ui.arriving.set(None);
    ui.say(why);
}

enum Way {
    In(GebietId),
    Ended,
}

/// What this device knows about getting into the Lauf. `None`: nothing yet.
fn way(core: Core, lauf: &LaufId) -> Option<Way> {
    core.peek(|i| {
        let known = i.device.world().laeufe.get(lauf)?;
        if known.status != LaufStatus::Active {
            // (the copy kept on the device may be older than the link: it may have been gone on with)
            return i.device.is_live().then_some(Way::Ended);
        }
        i.device.may_join(lauf, crate::core::now()).then(|| Way::In(known.blatt.gebiet.clone()))
    })
    .flatten()
}
