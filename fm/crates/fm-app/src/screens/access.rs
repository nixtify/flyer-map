//! The open invitations (FEATURES.md P5, design manifest §3): a section of the team list, each to hand on, name, hold longer or take back. A new one
//! is made in `beitreten::einladen`.
use crate::{
    app::state::{Place, Ui},
    core::Core,
    model::{search::fits, words},
    screens::{
        beitreten::teilen::{hand_on, Way},
        people::{ask, gruppe_namer, scope_words},
    },
    ui::*,
};
use fm_protocol::{Invite, PeopleAsk, Person};
use leptos::prelude::*;

/// The open invitations, as a section of the team list.
#[component]
pub fn OpenInvites(core: Core, ui: Ui, list: RwSignal<Vec<Person>>, invites: RwSignal<Vec<Invite>>) -> impl IntoView {
    let namer = StoredValue::new_local(gruppe_namer(core));
    let shown = move || {
        let q = ui.filter.get();
        let mut v: Vec<Invite> = invites
            .get()
            .into_iter()
            .filter(|i| fits(&format!("{} {} {}", i.label, words::role(i.role), namer.with_value(|f| scope_words(&i.scope, f))), &q))
            .collect();
        v.sort_by_key(|i| std::cmp::Reverse(i.not_after));
        v
    };
    let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
    // the window to change one: its name, and from now on how long it holds
    let changing: RwSignal<Option<(String, String)>> = RwSignal::new(None);
    let name = RwSignal::new(String::new());
    let days: RwSignal<Option<u32>> = RwSignal::new(None);
    Effect::new(move |_| {
        if let Some((_, l)) = changing.get() {
            name.set(l);
            days.set(None);
        }
    });
    let save = move || {
        let Some((id, _)) = changing.get_untracked() else { return };
        changing.set(None);
        if days.get_untracked().is_some() {
            ui.inviting.forget(&id);
        }
        ask(core, ui, list, invites, PeopleAsk::Change { id, label: name.get_untracked().trim().to_string(), valid_days: days.get_untracked() }, "Geändert");
    };
    const HOLDS: [(Option<u32>, &str); 5] = [(None, "Wie bisher"), (Some(1), "1 Tag"), (Some(3), "3 Tage"), (Some(7), "1 Woche"), (Some(28), "4 Wochen")];
    view! {
        <Dialog
            open=Signal::derive(move || changing.with(Option::is_some))
            title="Einladung ändern"
            on_close=move |()| changing.set(None)
            body=move || view! {
                <TextField label="Name" value=name on_input=move |v| name.set(v) max=60u32 on_enter=move |()| save() />
                <ul class="list dialog-list" role="radiogroup" aria-label="Gültig ab jetzt">
                    {HOLDS.into_iter().map(|(d, l)| radio_row(l.to_string(), None, Signal::derive(move || days.get() == d), move || days.set(d))).collect_view()}
                </ul>
            }
        >
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| changing.set(None) />
            <Button label="Speichern" tone=Tone::Filled on_click=move |()| save() />
        </Dialog>
        <Show when=move || !invites.with(Vec::is_empty)>
            <h3 class="list-heading">"Offene Einladungen"</h3>
        </Show>
        <ul class="list" aria-label="Offene Einladungen">
            <For each=shown key=|i| (i.id.clone(), i.code.clone(), i.label.clone(), i.not_after) let:invite>
                {
                    let id = invite.id.clone();
                    let place = namer.with_value(|f| scope_words(&invite.scope, f));
                    let until = crate::model::overview::date(invite.not_after, offset);
                    // with a name, the name leads and the role goes into the second line
                    let (headline, support) = if invite.label.is_empty() {
                        (words::role(invite.role).to_string(), format!("{place} · bis {until}"))
                    } else {
                        (invite.label.clone(), format!("{} · {place} · bis {until}", words::role(invite.role)))
                    };
                    let (cid, clabel) = (invite.id.clone(), invite.label.clone());
                    view! {
                        <li class="list-item two">
                            <span class="list-lead primary"><Icon name=IconName::Link /></span>
                            <button type="button" class="list-text state invite-open" aria-label=format!("Einladung ändern: {headline}") on:click=move |_| {
                                changing.set(Some((cid.clone(), clabel.clone())));
                            }>
                                <span class="list-headline">{headline.clone()}</span>
                                <span class="list-support">{support}</span>
                            </button>
                            <span class="list-trail">
                                {(!invite.code.is_empty()).then(|| {
                                    let invite = invite.clone();
                                    view! { <IconButton icon=IconName::Send label="Einladung teilen" on_click=move |()| hand_on(ui, &invite, Way::Share) /> }
                                })}
                                <IconButton icon=IconName::Trash label="Einladung zurückziehen" on_click=move |()| {
                                    ui.inviting.forget(&id);
                                    ask(core, ui, list, invites, PeopleAsk::Withdraw { id: id.clone() }, "Zurückgezogen")
                                } />
                            </span>
                        </li>
                    }
                }
            </For>
        </ul>
    }
}

/// A choice as a full row of a list: a round mark, the words, maybe a second line.
pub(crate) fn radio_row(label: String, support: Option<String>, chosen: Signal<bool>, pick: impl Fn() + 'static) -> impl IntoView {
    let two = support.is_some();
    view! {
        <li>
            <button type="button" class="list-item state pick-row" class:two=two role="radio" aria-checked=move || chosen.get().to_string() on:click=move |_| pick()>
                <span class="radio-dot" aria-hidden="true"></span>
                <span class="list-text">
                    <span class="list-headline">{label}</span>
                    {support.map(|s| view! { <span class="list-support">{s}</span> })}
                </span>
            </button>
        </li>
    }
}

/// Open the window to invite someone, over the team page.
pub fn open(ui: Ui) {
    ui.show(Place::Invite);
}
