//! Correcting a Lauf (FEATURES.md W7b), for who leads there: its name, whether it counts, and deleting it. Taking it back is a switch, for it can be
//! switched on again; only deleting is a page of its own, where one says what becomes of the houses.
use crate::{
    app::{
        draft::Draft,
        state::{Place, Ui},
    },
    core::Core,
    model::bilanz,
    screens::{
        bilanz::{hold, moment},
        gebiet::{act, act_ok},
    },
    text::t,
    ui::*,
};
use fm_domain::{BlattId, Body, Lauf, LaufId, LaufStatus};
use leptos::prelude::*;

fn held(core: Core, id: &LaufId) -> Option<Lauf> {
    core.read(|i| i.device.world().laeufe.get(id).cloned()).flatten()
}

/// The Lauf as it is now, with the marks it speaks of on the device while the page is open: what taking it back changes is seen at once.
fn followed(core: Core, id: LaufId) -> Memo<Option<Lauf>> {
    if let Some(l) = untrack(|| held(core, &id)) {
        let sheets: Vec<BlattId> = l.auch.into_iter().chain([l.blatt]).collect();
        sheets.into_iter().for_each(|blatt| hold(core, blatt));
    }
    Memo::new(move |_| held(core, &id))
}

#[component]
fn Gone() -> impl IntoView {
    view! { <Empty icon=IconName::Flag title=t().lauf_weg() text=t().lauf_weg_warum() /> }
}

/// When it was, how many were out, and how many houses they did (none while it does not count).
fn facts(l: &Lauf) -> impl IntoView {
    let when = bilanz::lauf_when(l.started_at, l.ended_at, moment(crate::core::now()), moment);
    let houses = (l.houses > 0 && l.zurueck.is_none()).then(|| t().allgemein_haeuser(l.houses));
    let what = [Some(t().allgemein_personen(l.persons)), houses].into_iter().flatten().collect::<Vec<_>>().join(", ");
    view! { <Row headline=when support=what lead=Lead::Icon(IconName::Flag) /> }
}

#[component]
pub fn LaufEdit(core: Core, ui: Ui, lauf: LaufId) -> impl IntoView {
    let info = followed(core, lauf.clone());
    let typed = ui.resume(&Place::LaufEdit(lauf.clone())).map(|draft| draft.name);
    let id = StoredValue::new(lauf);
    let name = RwSignal::new(typed.or_else(|| info.with_untracked(|l| l.as_ref().and_then(|l| l.name.clone()))).unwrap_or_default());
    let over = Memo::new(move |_| info.with(|l| l.as_ref().map(|l| l.status == LaufStatus::Ended)));
    let counts = Signal::derive(move || info.with(|l| l.as_ref().is_some_and(|l| l.zurueck.is_none())));
    let save = move || {
        let new = Some(name.get_untracked().trim().to_string()).filter(|n| !n.is_empty());
        if info.with_untracked(|l| l.as_ref().is_some_and(|l| l.name != new)) {
            act(core, ui, Body::RunRename { id: id.get_value(), name: new }, &t().lauf_pflege_umbenannt());
        }
        ui.back();
    };
    let delete = move || ui.show_keeping(Place::LaufRemove(id.get_value()), Draft { name: name.get_untracked(), ..Draft::default() });
    let acts = move || {
        let mut acts = Vec::new();
        if over.get() == Some(true) {
            acts.push(Act::new(IconName::Trash, t().lauf_pflege_loeschen(), delete).danger());
        }
        if over.get().is_some() {
            acts.push(Act::new(IconName::Check, t().lauf_pflege_speichern(), save));
        }
        acts
    };
    view! {
        <Show when=move || over.get().is_some() fallback=|| view! { <Gone /> }>
            <div class="stack">
                <TextField label=t().allgemein_name() value=name on_input=move |v| name.set(v) max=80u32 on_enter=move |()| save() />
                <ul class="list">
                    {move || info.get().as_ref().map(facts)}
                    <Show when=move || over.get() == Some(true)>
                        <Switch
                            label=Signal::derive(move || if counts.get() { t().lauf_pflege_zaehlt() } else { t().lauf_pflege_zaehlt_nicht() })
                            support=Signal::derive(move || if counts.get() { t().lauf_pflege_wie_markiert() } else { t().lauf_pflege_wie_vorher() })
                            icon=IconName::Check
                            on=counts
                            on_change=move |gilt| act(core, ui, Body::RunWithdraw { id: id.get_value(), gilt }, "")
                        />
                    </Show>
                </ul>
            </div>
        </Show>
        <Acts acts=Signal::derive(acts) />
    }
}

#[component]
pub fn LaufRemove(core: Core, ui: Ui, lauf: LaufId) -> impl IntoView {
    let info = followed(core, lauf);
    let there = Memo::new(move |_| info.with(Option::is_some));
    // whoever took it back wants its marks gone
    let keep = RwSignal::new(info.with_untracked(|l| l.as_ref().is_some_and(|l| l.zurueck.is_none())));
    let choice = move |keeps: bool, title: String, what: String| {
        view! {
            <li>
                <button type="button" class="list-item two state pick-row" role="radio" aria-checked=move || (keep.get() == keeps).to_string() on:click=move |_| keep.set(keeps)>
                    <span class="radio-dot" aria-hidden="true"></span>
                    <span class="list-text">
                        <span class="list-headline">{title}</span>
                        <span class="list-support">{what}</span>
                    </span>
                </button>
            </li>
        }
    };
    let acts = move || {
        let go = move || {
            let Some(l) = info.get_untracked() else { return };
            if !act_ok(core, ui, Body::RunRemove { id: l.id.clone(), gilt: keep.get_untracked(), ended_at: l.ended_at }) {
                return;
            }
            ui.note(t().lauf_pflege_geloescht());
            ui.leave(|place| matches!(place, Place::Lauf(id) | Place::LaufEdit(id) if *id == l.id));
        };
        there.get().then(|| Act::new(IconName::Trash, t().lauf_pflege_endgueltig(), go).words(t().lauf_pflege_endgueltig()).danger()).into_iter().collect()
    };
    view! {
        <Show when=move || there.get() fallback=|| view! { <Gone /> }>
            <div class="stack">
                <ul class="list">{move || info.get().as_ref().map(facts)}</ul>
                <ul class="list" role="radiogroup" aria-label=t().lauf_pflege_haeuser()>
                    {choice(true, t().lauf_pflege_behalten(), t().lauf_pflege_wie_markiert())}
                    {choice(false, t().lauf_pflege_zuruecknehmen(), t().lauf_pflege_wie_vorher())}
                </ul>
            </div>
        </Show>
        <Acts acts=Signal::derive(acts) />
    }
}
