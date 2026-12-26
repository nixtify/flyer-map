//! Reporting: one sentence and send. What is written stays until it is sent, also when the page is left on the way.
//!
//! Sending takes what was written out of the page at once and works on by itself, so a second tap finds nothing to send, and the next Meldung can be
//! written meanwhile. Only what the server refused, or what could be neither sent nor kept, comes back.
use super::log::LogView;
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
use fm_protocol::meldung::MAX_TEXT;
use leptos::{prelude::*, task::spawn_local};
use std::{cell::RefCell, collections::HashMap};

/// From so many characters before the end on, the field says how many are left.
const NEAR_THE_END: usize = 100;

/// What is being written.
#[derive(Clone, Debug, Default, PartialEq)]
struct Draft {
    idee: bool,
    text: String,
    without_log: bool,
    /// The log as it was read here: what was read is what is sent. Not read, it is gathered when it is sent.
    read: Option<String>,
    /// It was sent before and came back: under the same id the server takes it only once, should it have it after all.
    id: Option<String>,
    /// The error message it was begun from, as it was put into the text.
    quoted: String,
}

impl Draft {
    /// Begun from an error message: its words come first, the person adds theirs. What they have written already stays as it is.
    fn quote(&mut self, said: &str) {
        self.unquote();
        if self.text.trim().is_empty() {
            let quoted = format!("{said}\n");
            *self = Draft { text: quoted.clone(), quoted, ..Draft::default() };
        }
    }

    /// Nothing was added to the message: it is not something the person wrote.
    fn unquote(&mut self) {
        if !self.quoted.is_empty() && self.text == self.quoted {
            self.text.clear();
        }
        self.quoted.clear();
    }

    /// The person changes it: from now on it is another Meldung than the one that came back.
    fn change(&mut self, f: impl FnOnce(&mut Draft)) {
        f(self);
        self.id = None;
    }

    /// `back` could not be sent. What was begun meanwhile stays, below it.
    fn take_back(&mut self, back: Draft) {
        if self.text.trim().is_empty() {
            *self = back;
        } else {
            self.change(|d| d.text = format!("{}\n\n{}", back.text, d.text));
        }
    }

    fn art(&self) -> Art {
        if self.idee {
            Art::Idee
        } else {
            Art::Fehler
        }
    }

    fn with_log(&self) -> bool {
        !self.idee && !self.without_log
    }

    /// How many characters it has, as the server counts them.
    fn length(&self) -> usize {
        self.text.trim().encode_utf16().count()
    }
}

thread_local! {
    /// By who writes and in which Aktion: somebody else who signs in on this device does not find it, and what comes back finds its place.
    static DRAFTS: RefCell<HashMap<(String, String), ArcRwSignal<Draft>>> = RefCell::default();
}

fn draft(core: Core) -> ArcRwSignal<Draft> {
    DRAFTS.with_borrow_mut(|d| d.entry(whose(core).unwrap_or_default()).or_default().clone())
}

fn whose(core: Core) -> Option<(String, String)> {
    core.peek_remote(|r| (r.person.clone(), r.aktion.clone()))
}

/// Report what an error message `said`.
pub fn about(core: Core, ui: Ui, said: &str) {
    draft(core).update(|d| d.quote(said));
    ui.show(Place::Melden);
}

/// Once the page and its log are left, the log that was read is an old one: a fault may come after it that the next Meldung is about.
fn forget_the_log_on_leaving(core: Core, ui: Ui) {
    // (taken now: when the Aktion itself is left, it is not the open one any more by then)
    let draft = draft(core);
    on_cleanup(move || {
        if !matches!(ui.place.get_untracked(), Some(Place::Melden | Place::MeldenLog)) {
            draft.update_untracked(|d| {
                d.read = None;
                d.unquote();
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
    if now.length() == 0 {
        return;
    }
    draft.set(Draft::default());
    // (sent by the person, it is theirs: should it come back, it stays)
    now.quoted.clear();
    // what went wrong last time is over
    ui.snack.set(None);
    ui.note(t().meldung_wird_gesendet());
    ui.close();
    let id = now.id.get_or_insert_with(new_id).clone();
    spawn_local(async move {
        let written_at = crate::core::now();
        let log = match now.read.clone() {
            _ if !now.with_log() => None,
            None => gather(core).await,
            // (empty: there was none to read)
            read => read.filter(|l| !l.is_empty()),
        };
        let (version, geraet) = (diag::version(), geraet(&diag::device()));
        let what = Meldung { id, aktion_id: aktion_id.clone(), art: now.art(), text: now.text.trim().to_string(), version, geraet, written_at, log };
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
    let with_log = Memo::new(move |_| draft.with(|d| !d.without_log));
    let question = Signal::derive(move || if idee.get() { t().meldung_was_fehlt_dir() } else { t().meldung_was_ist_passiert() });
    let left = move || match length.get() {
        n if n + NEAR_THE_END >= MAX_TEXT => t().meldung_zeichen(n, MAX_TEXT),
        _ => String::new(),
    };
    let submit = Act::new(IconName::Send, t().meldung_senden(), move || send(core, ui))
        .words(t().meldung_senden())
        .disabled(Signal::derive(move || !(1..=MAX_TEXT).contains(&length.get())));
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
            <Show when=move || !idee.get()>
                <ul class="list">
                    <Switch
                        label=t().meldung_logs_gehen_mit()
                        support=t().meldung_logs_ohne()
                        on=with_log
                        on_change=move |on: bool| draft.update(|d| d.change(|d| d.without_log = !on))
                    />
                    <Show when=move || with_log.get()>
                        <Row headline=t().meldung_logs_ansehen() lead=Lead::Icon(IconName::Eye) on_click=move |()| ui.show(Place::MeldenLog)>
                            <Icon name=IconName::Chevron />
                        </Row>
                    </Show>
                </ul>
            </Show>
            <Acts acts=vec![submit] />
        </div>
    }
}

/// What goes along, to read before it is sent.
#[component]
pub fn MeldenLog(core: Core, ui: Ui) -> impl IntoView {
    forget_the_log_on_leaving(core, ui);
    let draft = RwSignal::from(draft(core));
    if draft.with_untracked(|d| d.read.is_none()) {
        spawn_local(async move {
            let found = gather(core).await.unwrap_or_default();
            // (gone, when the page was left before it could be read)
            draft.try_update(|d| d.read = Some(found));
        });
    }
    let read = Memo::new(move |_| draft.with(|d| d.read.clone()));
    move || match read.get() {
        Some(text) => view! { <LogView text=text /> }.into_any(),
        None => view! { <Loading label=t().allgemein_laedt() /> }.into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &str) -> Draft {
        Draft { text: text.into(), id: Some("m-1".into()), ..Draft::default() }
    }

    #[test]
    fn what_could_not_be_sent_comes_back_and_loses_nothing() {
        let mut now = Draft::default();
        now.take_back(written("Karte leer"));
        assert_eq!(now, written("Karte leer"), "unchanged it is the same Meldung, under the same id");
        now.text = "Etwas Neues".into();
        now.take_back(written("Karte leer"));
        assert_eq!((now.text.as_str(), now.id), ("Karte leer\n\nEtwas Neues", None));
    }

    #[test]
    fn an_error_message_begins_a_report_and_takes_nothing_from_one() {
        let mut now = Draft::default();
        now.quote("Geht nicht");
        assert_eq!(now.text, "Geht nicht\n");
        now.quote("Geht wieder nicht");
        assert_eq!(now.text, "Geht wieder nicht\n", "nothing was added to the first one");
        now.text.push_str("beim Teilen");
        now.quote("Noch etwas");
        assert_eq!(now.text, "Geht wieder nicht\nbeim Teilen", "what somebody wrote stays");
        let mut left = Draft::default();
        left.quote("Geht nicht");
        left.unquote();
        assert_eq!(left, Draft::default(), "left as it was, it is no draft");
    }

    #[test]
    fn what_came_back_and_was_changed_is_another_meldung() {
        let mut now = written("Karte leer");
        now.change(|d| d.text.push('!'));
        assert_eq!(now.id, None, "the server would keep the old words under the old id");
    }
}
