//! Reporting: one sentence and send. What is written stays until it is sent, also when the page is left on the way.
use super::{log::LogView, Actions};
use crate::{
    app::state::{Place, Ui},
    core::{
        meldung::{self, Art, Became, Meldung},
        Core,
    },
    diag,
    model::meldung::geraet,
    text::t,
    ui::*,
};
use leptos::{prelude::*, task::spawn_local};
use std::cell::RefCell;

/// The most the server takes, in characters.
const MOST: u32 = 1_000;
/// A log gathered so long ago is gathered again (ms): the fault may have come after it.
const FRESH_MS: u64 = 5 * 60_000;

/// What is being written, and for whom: somebody else who signs in on this device does not find it.
#[derive(Clone, Default)]
struct Draft {
    whose: (String, String),
    idee: bool,
    text: String,
    without_log: bool,
    /// What goes along, as it was when the page was opened: what can be read there is what is sent.
    log: Option<(u64, String)>,
}

thread_local! {
    static DRAFT: RefCell<Draft> = RefCell::new(Draft::default());
}

fn whose(core: Core) -> Option<(String, String)> {
    core.peek_remote(|r| (r.person.clone(), r.aktion.clone()))
}

fn draft(core: Core) -> Draft {
    let whose = whose(core).unwrap_or_default();
    DRAFT.with(|d| {
        let mut d = d.borrow_mut();
        if d.whose != whose {
            *d = Draft { whose, ..Draft::default() };
        }
        d.clone()
    })
}

fn change(f: impl FnOnce(&mut Draft)) {
    DRAFT.with(|d| f(&mut d.borrow_mut()));
}

/// The log that goes along: the one of the draft while it is fresh.
async fn gather(core: Core) -> Option<String> {
    let now = crate::core::now();
    if let Some((at, log)) = draft(core).log {
        if now.saturating_sub(at) < FRESH_MS {
            return Some(log);
        }
    }
    let findings = crate::screens::diag::snap(core).map(|s| s.report.findings).unwrap_or_default();
    let log = diag::sent(findings).await?;
    change(|d| d.log = Some((now, log.clone())));
    Some(log)
}

/// An id nobody else has: the server takes the same one only once.
fn new_id() -> String {
    let part = || format!("{:08x}", (js_sys::Math::random() * f64::from(u32::MAX)) as u32);
    format!("m-{}{}{}", part(), part(), part())
}

#[component]
pub fn Melden(core: Core, ui: Ui) -> impl IntoView {
    let was = draft(core);
    let art = RwSignal::new(if was.idee { Art::Idee } else { Art::Fehler });
    let text = RwSignal::new(was.text);
    let with_log = RwSignal::new(!was.without_log);
    let sending = RwSignal::new(false);
    // gathered now, so that opening it and sending do not wait
    spawn_local(async move {
        gather(core).await;
    });
    let send = move |()| {
        let Some((person, aktion_id)) = whose(core) else { return };
        let (art, words) = (art.get_untracked(), text.get_untracked().trim().to_string());
        let wanted = art == Art::Fehler && with_log.get_untracked();
        sending.set(true);
        spawn_local(async move {
            let log = if wanted { gather(core).await } else { None };
            let (version, geraet) = (diag::version(), geraet(&diag::device()));
            let what = Meldung { id: new_id(), aktion_id, art, text: words, version, geraet, written_at: crate::core::now(), log };
            let became = meldung::report(&person, &what).await;
            sending.try_set(false);
            match became {
                Became::Sent => ui.note(t().meldung_angekommen()),
                Became::Waiting => ui.note(t().meldung_wartet()),
                Became::Refused => return ui.say(t().meldung_abgelehnt()),
                Became::Lost => return ui.say(t().meldung_verloren()),
            }
            change(|d| *d = Draft::default());
            // only what is still open here: the person may have gone on
            if ui.place.get_untracked() == Some(Place::Melden) {
                ui.close();
            }
        });
    };
    let question = Signal::derive(move || if art.get() == Art::Idee { t().meldung_was_fehlt_dir() } else { t().meldung_was_ist_passiert() });
    view! {
        <div class="stack meldung-form">
            <Choice
                label=t().meldung_art()
                options=vec![(Art::Fehler, t().meldung_fehler(), Some(IconName::Warning)), (Art::Idee, t().meldung_idee(), Some(IconName::Message))]
                tonal=true
                value=art
                on_change=move |a| {
                    art.set(a);
                    change(|d| d.idee = a == Art::Idee);
                }
            />
            <TextField
                label=question
                value=text
                area=true
                max=MOST
                on_input=move |v: String| {
                    change(|d| d.text.clone_from(&v));
                    text.set(v);
                }
            />
            <Show when=move || art.get() == Art::Fehler>
                <ul class="list">
                    <Switch
                        label=t().meldung_logs_gehen_mit()
                        support=t().meldung_logs_ohne()
                        on=with_log
                        on_change=move |on: bool| {
                            with_log.set(on);
                            change(|d| d.without_log = !on);
                        }
                    />
                    <Show when=move || with_log.get()>
                        <Row headline=t().meldung_logs_ansehen() lead=Lead::Icon(IconName::Eye) on_click=move |()| ui.show(Place::MeldenLog)>
                            <Icon name=IconName::Chevron />
                        </Row>
                    </Show>
                </ul>
            </Show>
            <Actions>
                <Button
                    label=t().meldung_senden()
                    tone=Tone::Filled
                    icon=IconName::Send
                    busy=sending
                    disabled=Signal::derive(move || text.with(|t| t.trim().is_empty()))
                    on_click=send
                />
            </Actions>
        </div>
    }
}

/// What goes along, to read before it is sent.
#[component]
pub fn MeldenLog(core: Core) -> impl IntoView {
    let log = RwSignal::new(None::<String>);
    spawn_local(async move {
        let found = gather(core).await.unwrap_or_default();
        log.try_set(Some(found));
    });
    move || match log.get() {
        Some(text) => view! { <LogView text=text /> }.into_any(),
        None => view! { <Loading label=t().allgemein_laedt() /> }.into_any(),
    }
}
