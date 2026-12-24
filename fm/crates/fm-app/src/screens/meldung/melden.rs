//! Reporting: one sentence and send. What is written stays until it is sent, also when the page is left on the way.
//!
//! Sending takes what was written out of the page at once and works on by itself, so a second tap finds nothing to send, and the next Meldung can be
//! written meanwhile. Only what the server refused, or what could be neither sent nor kept, comes back.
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
use fm_protocol::meldung::MAX_TEXT;
use leptos::{prelude::*, task::spawn_local};

/// From so many characters before the end on, the field says how many are left.
const NEAR_THE_END: usize = 100;

/// What is being written, and for whom: somebody else who signs in on this device does not find it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Draft {
    whose: (String, String),
    idee: bool,
    text: String,
    without_log: bool,
    /// The log as it was read here: what was read is what is sent. Not read, it is gathered when it is sent.
    read: Option<String>,
    /// It was sent before and came back: under the same id the server takes it only once, should it have it after all.
    id: Option<String>,
}

impl Draft {
    /// The person changes it: from now on it is another Meldung than the one that came back.
    fn change(&mut self, f: impl FnOnce(&mut Draft)) {
        f(self);
        self.id = None;
    }

    /// `back` could not be sent. What was begun meanwhile stays, below it.
    fn take_back(&mut self, back: Draft) {
        if self.whose != back.whose {
            return;
        }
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
    static DRAFT: ArcRwSignal<Draft> = ArcRwSignal::new(Draft::default());
}

fn draft(core: Core) -> ArcRwSignal<Draft> {
    let whose = whose(core).unwrap_or_default();
    let draft = DRAFT.with(Clone::clone);
    if draft.with_untracked(|d| d.whose != whose) {
        draft.set(Draft { whose, ..Draft::default() });
    }
    draft
}

fn whose(core: Core) -> Option<(String, String)> {
    core.peek_remote(|r| (r.person.clone(), r.aktion.clone()))
}

/// Once the page and its log are left, the log that was read is an old one: a fault may come after it that the next Meldung is about.
fn forget_the_log_on_leaving(core: Core, ui: Ui) {
    on_cleanup(move || {
        if !matches!(ui.place.get_untracked(), Some(Place::Melden | Place::MeldenLog)) {
            draft(core).update_untracked(|d| d.read = None);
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
    let draft = draft(core);
    let mut now = draft.get_untracked();
    if now.length() == 0 || now.whose.0.is_empty() {
        return;
    }
    draft.set(Draft { whose: now.whose.clone(), ..Draft::default() });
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
        let (person, aktion_id) = now.whose.clone();
        let (version, geraet) = (diag::version(), geraet(&diag::device()));
        let what = Meldung { id, aktion_id, art: now.art(), text: now.text.trim().to_string(), version, geraet, written_at, log };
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
        let open = Callback::new(move |()| ui.show(Place::Melden));
        ui.snack.set(Some(Snack { text: why, action: Some((t().meldung_ansehen(), open)) }));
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
            <Actions>
                <Button
                    label=t().meldung_senden()
                    tone=Tone::Filled
                    icon=IconName::Send
                    disabled=Signal::derive(move || !(1..=MAX_TEXT).contains(&length.get()))
                    on_click=move |()| send(core, ui)
                />
            </Actions>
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
        Draft { whose: ("p".into(), "a".into()), text: text.into(), id: Some("m-1".into()), ..Draft::default() }
    }

    #[test]
    fn what_could_not_be_sent_comes_back_and_loses_nothing() {
        let mut now = Draft { whose: ("p".into(), "a".into()), ..Draft::default() };
        now.take_back(written("Karte leer"));
        assert_eq!(now, written("Karte leer"), "unchanged it is the same Meldung, under the same id");
        now.text = "Etwas Neues".into();
        now.take_back(written("Karte leer"));
        assert_eq!((now.text.as_str(), now.id), ("Karte leer\n\nEtwas Neues", None));
    }

    #[test]
    fn what_came_back_and_was_changed_is_another_meldung() {
        let mut now = written("Karte leer");
        now.change(|d| d.text.push('!'));
        assert_eq!(now.id, None, "the server would keep the old words under the old id");
    }

    #[test]
    fn nobody_finds_what_somebody_else_wrote() {
        let mut now = Draft { whose: ("q".into(), "a".into()), ..Draft::default() };
        now.take_back(written("Karte leer"));
        assert_eq!(now.text, "");
    }
}
