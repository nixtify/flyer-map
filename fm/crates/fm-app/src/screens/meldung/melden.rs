//! Reporting: one sentence and send. What is written stays until it is sent, also when the page is left on the way.
//!
//! Sending takes what was written out of the page at once and works on by itself, so a second tap finds nothing to send, and the next Meldung can be
//! written meanwhile. Only what the server refused, or what could be neither sent nor kept, comes back.
use super::{
    bereich::{sign, Bereiche},
    bild::{Bild, BildWahl, Gewaehlt},
    entwurf::Draft,
    is_reporting,
    log::LogView,
    may_read, offset,
};
use crate::{
    app::state::{Place, Ui},
    core::{
        meldung::{self, Art, Became, Bereich, Meldung},
        Core,
    },
    diag,
    model::meldung::{bereich, when},
    screens::diag::table,
    text::t,
    ui::*,
};
use fm_protocol::meldung::MAX_TEXT;
use leptos::{prelude::*, task::spawn_local};
use std::{cell::RefCell, collections::HashMap};

/// From so many characters before the end on, the field says how many are left.
const NEAR_THE_END: usize = 100;

thread_local! {
    /// By who writes and in which Aktion: somebody else who signs in on this device does not find it, and what comes back finds its place.
    static DRAFTS: RefCell<HashMap<(String, String), ArcRwSignal<Draft>>> = RefCell::default();
}

pub(super) fn draft(core: Core) -> ArcRwSignal<Draft> {
    DRAFTS.with_borrow_mut(|d| d.entry(whose(core).unwrap_or_default()).or_default().clone())
}

/// Is there something that was not sent yet? It is only here, and gone when the app starts anew. That of another Aktion or person counts too: it
/// is as much lost.
pub fn unsent() -> bool {
    DRAFTS.with_borrow(|d| d.values().any(|d| !d.with_untracked(Draft::is_blank)))
}

fn whose(core: Core) -> Option<(String, String)> {
    core.peek_remote(|r| (r.person.clone(), r.aktion.clone()))
}

/// Report what an error message `said`.
pub fn about(core: Core, ui: Ui, said: &str) {
    draft(core).update(|d| d.quote(said));
    ui.show(Place::Melden);
}

/// The page with an idea chosen.
pub fn idea(core: Core) -> Place {
    write(core, true)
}

/// The page with a fault chosen.
pub fn fault(core: Core) -> Place {
    write(core, false)
}

/// What was begun there before stays, and is what they chose now.
fn write(core: Core, idee: bool) -> Place {
    let draft = draft(core);
    if draft.with_untracked(|d| d.idee != idee) {
        draft.update(|d| d.change(|d| d.idee = idee));
    }
    Place::Melden
}

/// Once the page and its log are left, the log that was read is an old one: a fault may come after it that the next Meldung is about.
fn forget_the_log_on_leaving(core: Core, ui: Ui) {
    // (taken now: when the Aktion itself is left, it is not the open one any more by then)
    let draft = draft(core);
    on_cleanup(move || {
        if !ui.place.with_untracked(is_reporting) {
            draft.update_untracked(|d| {
                d.read = None;
                d.unquote();
                // nothing was written: the next one begins anew
                if !d.is_worth_keeping() {
                    *d = Draft::default();
                }
            });
        }
    });
}

async fn gather(core: Core) -> Option<String> {
    let findings = crate::screens::diag::snap(core).map(|s| s.report.findings).unwrap_or_default();
    diag::sent(findings).await
}

/// An id nobody else has.
fn new_id() -> String {
    let part = || format!("{:08x}", (js_sys::Math::random() * f64::from(u32::MAX)) as u32);
    format!("m-{}{}{}", part(), part(), part())
}

/// Take what is written on its way.
fn send(core: Core, ui: Ui) {
    let Some((person, aktion_id)) = whose(core) else { return };
    let draft = draft(core);
    let mut now = draft.get_untracked();
    if !now.ready() {
        return;
    }
    draft.set(Draft::default());
    // (sent by the person, it is theirs: should it come back, it stays)
    now.quoted.clear();
    // (and what goes along is settled, whoever they are when it comes back)
    let with_log = now.with_log(may_read(core));
    now.log = Some(with_log);
    // what went wrong last time is over
    ui.snack.set(None);
    ui.note(t().meldung_wird_gesendet());
    ui.close();
    let id = now.id.get_or_insert_with(new_id).clone();
    spawn_local(async move {
        let written_at = crate::core::now();
        let log = match now.read.clone() {
            _ if !with_log => None,
            None => gather(core).await,
            // (empty: there was none to read)
            read => read.filter(|l| !l.is_empty()),
        };
        let what = now.meldung(id, aktion_id.clone(), written_at, log);
        let why = match meldung::report(&person, &what).await {
            Became::Sent => return ui.note(t().meldung_angekommen()),
            Became::Offline => return ui.note(t().meldung_wartet()),
            Became::Enough => return ui.note(t().meldung_wartet_bis_morgen()),
            Became::Later => return ui.note(t().meldung_wartet_noch()),
            Became::Refused => t().meldung_abgelehnt(),
            Became::Lost => t().meldung_verloren(),
        };
        // ("is being sent" is not true any more)
        ui.note("");
        draft.update(|d| d.take_back(now));
        // (it is there again in its Aktion, not in another one opened meanwhile)
        let here = whose(core) == Some((person, aktion_id));
        ui.snack.set(Some(if here { Snack::with(why, t().meldung_ansehen(), move || ui.show(Place::Melden)) } else { Snack::tell(why) }));
    });
}

#[component]
pub fn Melden(core: Core, ui: Ui) -> impl IntoView {
    forget_the_log_on_leaving(core, ui);
    let draft = RwSignal::from(draft(core));
    let idee = Memo::new(move |_| draft.with(|d| d.idee));
    let length = Memo::new(move |_| draft.with(Draft::length));
    let leitung = may_read(core);
    let with_log = Memo::new(move |_| draft.with(|d| d.with_log(leitung)));
    let question = Signal::derive(move || if idee.get() { t().meldung_was_fehlt_dir() } else { t().meldung_was_ist_passiert() });
    let left = move || match length.get() {
        n if n + NEAR_THE_END >= MAX_TEXT => t().meldung_zeichen(n, MAX_TEXT),
        _ => String::new(),
    };
    let submit = Act::new(IconName::Send, t().meldung_senden(), move || send(core, ui))
        .words(t().meldung_senden())
        .disabled(Signal::derive(move || !draft.with(Draft::ready)));
    let place = Memo::new(move |_| draft.with(|d| d.bereich));
    view! {
        <div class="stack meldung-form">
            <Choice
                label=t().meldung_art()
                options=vec![(Art::Fehler, t().meldung_fehler(), Some(IconName::Warning)), (Art::Idee, t().meldung_idee(), Some(IconName::Message))]
                tonal=true
                value=Signal::derive(move || draft.with(Draft::art))
                on_change=move |a| draft.update(|d| d.change(|d| d.idee = a == Art::Idee))
            />
            <TextField
                label=question
                value=Signal::derive(move || draft.with(|d| d.text.clone()))
                area=true
                max=MAX_TEXT as u32
                help=Signal::derive(left)
                bad=Signal::derive(move || { length.get() > MAX_TEXT })
                on_input=move |v: String| draft.update(|d| d.change(|d| d.text = v))
            />
            <Gewaehlt draft=draft />
            <ul class="list">
                <Show when=move || !idee.get()>
                    {move || {
                        let lead = Lead::Icon(place.get().map_or(IconName::MapPin, sign));
                        view! {
                            <Row
                                headline=t().meldung_wo_hakt_es()
                                support=place.get().map_or_else(|| t().meldung_freiwillig(), bereich)
                                lead=lead
                                on_click=move |()| ui.show(Place::MeldenBereich)
                            >
                                <Icon name=IconName::Chevron />
                            </Row>
                        }
                    }}
                    <Switch
                        label=t().meldung_logs_mitsenden()
                        support=t().meldung_logs_ohne()
                        on=with_log
                        on_change=move |on: bool| draft.update(|d| d.change(|d| d.log = Some(on)))
                    />
                </Show>
                <BildWahl core=core ui=ui />
                <Row headline=t().meldung_was_gesendet_wird() lead=Lead::Icon(IconName::Eye) on_click=move |()| ui.show(Place::MeldenLog)>
                    <Icon name=IconName::Chevron />
                </Row>
            </ul>
            <Acts acts=vec![submit] />
        </div>
    }
}

/// Where it hurts, one tap; also a way to begin.
#[component]
pub fn MeldenBereich(core: Core, ui: Ui) -> impl IntoView {
    forget_the_log_on_leaving(core, ui);
    let draft = RwSignal::from(draft(core));
    let chosen = Signal::derive(move || draft.with(Draft::where_it_hurts));
    let go = move |idee: bool, bereich: Option<Bereich>| {
        draft.update(|d| d.change(|d| (d.idee, d.bereich) = (idee, bereich)));
        ui.show(Place::Melden);
    };
    view! {
        <ul class="list">
            <Bereiche chosen=chosen choose=move |b| go(false, Some(b)) />
            <Row headline=t().meldung_idee_statt_fehler() lead=Lead::Icon(IconName::Message) on_click=move |()| go(true, None)>
                <Icon name=IconName::Chevron />
            </Row>
        </ul>
    }
}

/// All that is sent, to read before.
#[component]
pub fn MeldenLog(core: Core, ui: Ui) -> impl IntoView {
    forget_the_log_on_leaving(core, ui);
    let draft = RwSignal::from(draft(core));
    let with_log = draft.with_untracked(|d| d.with_log(may_read(core)));
    if with_log && draft.with_untracked(|d| d.read.is_none()) {
        spawn_local(async move {
            let found = gather(core).await.unwrap_or_default();
            // (gone, when the page was left before it could be read)
            draft.try_update(|d| d.read = Some(found));
        });
    }
    let state = Memo::new(move |_| draft.with(|d| (d.read.clone(), d.picking)));
    move || match state.get() {
        // (what is shown is all that goes: so the picture is waited for too)
        (_, true) => view! { <Loading label=t().allgemein_laedt() /> }.into_any(),
        (None, _) if with_log => view! { <Loading label=t().allgemein_laedt() /> }.into_any(),
        (log, _) => {
            let log = log.filter(|l| with_log && !l.is_empty());
            all_of(draft.with_untracked(|d| d.meldung(String::new(), String::new(), crate::core::now(), log))).into_any()
        }
    }
}

fn all_of(m: Meldung) -> impl IntoView {
    let (icon, art) = if m.art == Art::Idee { (IconName::Message, t().meldung_idee()) } else { (IconName::Warning, t().meldung_fehler()) };
    let more = [m.bereich.map(bereich), m.schwer.then(|| t().meldung_schwer())].into_iter().flatten();
    let art = std::iter::once(art).chain(more).collect::<Vec<_>>().join(" · ");
    let device = [(t().meldung_version(), m.version), (t().meldung_geraet(), m.geraet)];
    view! {
        <div class="stack meldung-eine">
            {(!m.text.is_empty()).then(|| view! { <p class="meldung-text">{m.text}</p> })}
            {m.bild.map(|jpeg| view! { <Bild jpeg=jpeg /> })}
            <ul class="list">
                <Row headline=art lead=Lead::Icon(icon) />
                <Row headline=when(m.written_at, m.written_at, offset()) lead=Lead::Icon(IconName::Later) />
            </ul>
            {match m.log {
                Some(log) => view! { <LogView text=log /> }.into_any(),
                None => table(&t().meldung_geraet(), device.into()).into_any(),
            }}
        </div>
    }
}
