//! The people of a Gruppe, and one of them. Whoever joins without an account is a person per device: removing one of these removes that device.
use super::{online, Seite};
use crate::{
    app::state::{Place, Teil},
    model::{einladen::SEARCH_FROM, gruppe, search::fits, words},
    screens::bilanz::moment,
    text::t,
    ui::*,
};
use fm_protocol::{PeopleAsk, Person};
use fm_rights::{may_take, Grant, Role};
use leptos::prelude::*;

fn seen(person: &Person, here: bool) -> String {
    match person.last_seen {
        _ if here => t().gruppe_gerade_da(),
        Some(at) => t().gruppe_zuletzt(gruppe::last_seen(at, crate::core::now(), moment)),
        None => t().gruppe_kein_geraet(),
    }
}

#[component]
pub fn Personen(seite: Seite) -> impl IntoView {
    let here = online(seite.core);
    let (find, shown) = (RwSignal::new(String::new()), RwSignal::new(ROWS));
    let members = Memo::new(move |_| seite.members());
    let fitting = Memo::new(move |_| find.with(|q| members.with(|m| m.iter().filter(|p| fits(&p.name, q)).cloned().collect::<Vec<_>>())));
    let me = seite.core.peek(|i| i.device.me().principal.clone()).unwrap_or_default();
    let row = move |person: Person| {
        let (id, who) = (seite.id.get_value(), person.principal.clone());
        let is_here = Signal::derive(move || here.with(|o| o.contains(&who)));
        let role = gruppe::role_in(&person, &id).filter(|r| *r != Role::Member).map(words::role);
        let name = if person.principal == me { format!("{} ({})", person.name, t().lauf_du()) } else { person.name.clone() };
        let to = Teil::Person(person.principal.clone());
        let avatar = person.name.clone();
        let line = move || role.map(str::to_string).into_iter().chain([seen(&person, is_here.get())]).collect::<Vec<_>>().join(", ");
        view! {
            <li>
                <button type="button" class="list-item two state" on:click=move |_| seite.show(to.clone())>
                    <Avatar name=avatar />
                    <span class="list-text">
                        <span class="list-headline">{name}</span>
                        <span class="list-support">{line}</span>
                    </span>
                    <span class="list-trail">
                        <Show when=move || is_here.get()><span class="online-dot" aria-hidden="true"></span></Show>
                        <Icon name=IconName::Chevron />
                    </span>
                </button>
            </li>
        }
    };
    let invite = Act::new(IconName::Plus, t().allgemein_einladen(), move || seite.ui.show(Place::Invite));
    let acts = if seite.may_invite(Role::Member) { vec![invite] } else { Vec::new() };
    let drawn = Memo::new(move |_| fitting.with(|f| f.iter().take(shown.get()).cloned().collect::<Vec<_>>()));
    view! {
        <div class="stack">
            <Show when=move || members.with(|m| m.len() >= SEARCH_FROM)><SearchField label=t().gruppe_person_suchen() value=find /></Show>
            <Show when=move || members.with(Vec::is_empty)><Empty icon=IconName::Users title=t().gruppe_niemand() /></Show>
            <Show when=move || !members.with(Vec::is_empty) && fitting.with(Vec::is_empty)><p class="body muted">{t().allgemein_nichts_gefunden()}</p></Show>
            <ul class="list" aria-label=t().gruppe_personen()>
                <For each=move || drawn.get() key=|p| (p.principal.clone(), p.name.clone(), p.last_seen, p.grants.clone()) children=row.clone() />
            </ul>
            <More total=Signal::derive(move || fitting.with(Vec::len)) shown=shown />
        </div>
        <Acts acts=Signal::stored(acts) />
    }
}

/// What of theirs in this Gruppe the person may take: all of it, or nothing.
fn theirs(seite: Seite, who: &str) -> Vec<Grant> {
    let id = seite.id.get_value();
    let grants: Vec<Grant> =
        seite.members().iter().filter(|p| p.principal == who).flat_map(|p| p.grants.iter().filter(|g| gruppe::is_in(g, &id)).cloned()).collect();
    let may = seite.core.peek(|i| {
        let me = i.device.me();
        me.principal != who && grants.iter().all(|g| may_take(&me.access, crate::core::now(), g).is_allowed())
    });
    if may.unwrap_or(false) {
        grants
    } else {
        Vec::new()
    }
}

/// One of them: their role, and when they were last here.
#[component]
pub fn Eine(seite: Seite, who: String) -> impl IntoView {
    let here = online(seite.core);
    let who = StoredValue::new(who);
    let person = Memo::new(move |_| seite.members().into_iter().find(|p| who.with_value(|w| *w == p.principal)));
    let may_remove = Memo::new(move |_| !who.with_value(|w| theirs(seite, w)).is_empty());
    let acts = Signal::derive(move || {
        let act = || Act::new(IconName::Trash, t().gruppe_person_entfernen(), move || seite.show(Teil::Entfernen(who.get_value()))).danger();
        may_remove.get().then(act).into_iter().collect::<Vec<_>>()
    });
    let facts = move || {
        let person = person.get()?;
        let role = gruppe::role_in(&person, &seite.id.get_value()).map(words::role)?;
        let when = if here.with(|o| o.contains(&person.principal)) {
            t().gruppe_gerade_da()
        } else {
            person.last_seen.map_or_else(|| t().gruppe_kein_geraet(), |at| gruppe::last_seen(at, crate::core::now(), moment))
        };
        Some(view! {
            <ul class="list">
                <Row headline=t().gruppe_rolle() support=role.to_string() lead=Lead::Icon(IconName::Shield) />
                <Row headline=t().gruppe_zuletzt_da() support=when lead=Lead::Icon(IconName::Later) />
            </ul>
        })
    };
    view! {
        <div class="stack">{facts}</div>
        <Acts acts=acts />
    }
}

/// Taking somebody out of the Gruppe, which cannot be taken back: they have to join again.
#[component]
pub fn Entfernen(seite: Seite, who: String) -> impl IntoView {
    let who = StoredValue::new(who);
    let busy = RwSignal::new(false);
    let grants = Memo::new(move |_| who.with_value(|w| theirs(seite, w)));
    // (known once the people are, and still said while they go)
    let name = Memo::new(move |was: Option<&String>| {
        let there = seite.members().into_iter().find(|p| who.with_value(|w| *w == p.principal)).map(|p| p.name);
        there.or_else(|| was.cloned()).unwrap_or_default()
    });
    let remove = move || {
        busy.set(true);
        let asks = grants.get_untracked().into_iter().map(|grant| PeopleAsk::Revoke { principal: who.get_value(), grant }).collect();
        let ui = seite.ui;
        seite.core.change_people(asks, move |done| {
            // (the page may be closed by now; that it was refused is still said)
            let closed = busy.try_set(false).is_some();
            match done {
                Ok(()) if closed => {}
                Ok(()) => {
                    seite.ui.note(t().gruppe_entfernt());
                    seite.leave(|teil| matches!(teil, Teil::Person(w) | Teil::Entfernen(w) if who.with_value(|who| who == w)));
                }
                Err(why) => ui.say(why),
            }
        });
    };
    let nothing = Signal::derive(move || busy.get() || grants.with(Vec::is_empty));
    let act = Act::new(IconName::Trash, t().gruppe_person_entfernen(), remove).words(t().gruppe_entfernen()).danger().disabled(nothing);
    view! {
        <div class="stack">
            <ul class="list">
                <Row headline=Signal::derive(move || name.get()) lead=Lead::Icon(IconName::Users) />
                <Row headline=t().gruppe_zugang_endet() lead=Lead::Icon(IconName::Lock) />
            </ul>
        </div>
        <Acts acts=Signal::stored(vec![act]) />
    }
}
