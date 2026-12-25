//! Inviting on one screen (`Place::Invite`, FEATURES.md P5): whom, where to and how long the link holds, all of it to be seen and set beforehand, so
//! that who changes nothing only shares. The link is made when it is first needed (shared, copied, shown as a QR code), once per choice. Only
//! what `fm_rights::may_grant` allows is offered; the directory decides.
use super::teilen::{copy_code, hand_on, Way};
use crate::{
    app::state::Ui,
    core::Core,
    model::einladen::{places, shown, start_at, Target, Who, DAYS, HOLDS, SEARCH_FROM},
    platform::join_link,
    screens::access::radio_row,
    text::t,
    ui::*,
};
use fm_protocol::{display_code, Invite, Offer};
use fm_rights::{may_grant, Role, Scope};
use leptos::prelude::*;

/// Every role and place the person may invite to.
pub fn targets(core: Core) -> Vec<Target> {
    core.peek(|i| {
        let frame = i.device.aktion();
        let (org, aktion) = (&frame.org, &frame.aktion);
        let whole = (Scope::Aktion { org: org.clone(), aktion: aktion.clone() }, None);
        let gruppen = i.device.world().gruppen.values().filter(|h| !h.deleted).map(|h| {
            let scope = Scope::Gruppe { org: org.clone(), aktion: aktion.clone(), gruppe: h.value.id.clone() };
            (scope, Some(h.value.name.clone()))
        });
        let (access, now) = (&i.device.me().access, crate::core::now());
        let roles = [Role::Admin, Role::Lead, Role::Member, Role::Helper, Role::Viewer];
        std::iter::once(whole)
            .chain(gruppen)
            .flat_map(|(scope, name)| roles.map(|role| (role, scope.clone(), name.clone())))
            .filter(|(role, scope, _)| may_grant(access, now, *role, scope).is_allowed())
            .filter_map(|(role, scope, name)| Target::new(role, scope, name))
            .collect()
    })
    .unwrap_or_default()
}

fn who_words(who: Who) -> (String, IconName) {
    match who {
        Who::Members => (t().einladen_mitglieder(), IconName::Brush),
        Who::Helpers => (t().einladen_helfer(), IconName::Hand),
        Who::Leads => (t().einladen_leitung(), IconName::Shield),
        Who::Viewers => (t().einladen_zuschauer(), IconName::Eye),
    }
}

fn days_words(days: u32) -> String {
    if days >= 7 {
        t().einladen_wochen(days / 7)
    } else {
        t().einladen_tage(days)
    }
}

/// A few things to choose from beside each other, equally wide.
#[component]
fn Tiles<T: Copy + PartialEq + Send + Sync + 'static>(
    #[prop(into)] label: String,
    options: Vec<(T, String, Option<IconName>)>,
    #[prop(into)] value: Signal<T>,
    #[prop(into)] on_change: Callback<T>,
) -> impl IntoView {
    let across = format!("--n: {}", options.len());
    view! {
        <div class="invite-tiles" role="radiogroup" aria-label=label style=across>
            {options
                .into_iter()
                .map(|(option, words, icon)| view! {
                    <button type="button" role="radio" class="invite-tile state" aria-checked=move || (value.get() == option).to_string() on:click=move |_| on_change.run(option)>
                        {icon.map(|name| view! { <Icon name=name /> })}
                        <span>{words}</span>
                    </button>
                })
                .collect_view()}
        </div>
    }
}

/// Where to: a short list of all places, or the first few of a long one with a search over it.
#[component]
fn Where(#[prop(into)] places: Signal<Vec<Target>>, #[prop(into)] place: Signal<usize>, #[prop(into)] on_pick: Callback<usize>) -> impl IntoView {
    let (find, all) = (RwSignal::new(String::new()), RwSignal::new(false));
    let names = Memo::new(move |_| places.get().into_iter().map(|p| p.gruppe.unwrap_or_else(|| t().einladen_ganze_aktion())).collect::<Vec<_>>());
    let list = Memo::new(move |_| names.with(|n| shown(n, place.get(), &find.get(), all.get())));
    view! {
        <Show when=move || names.with(|n| n.len() >= SEARCH_FROM)>
            <div class="searchbar small">
                <Icon name=IconName::Search />
                <input
                    type="search"
                    placeholder=t().einladen_gruppe_suchen()
                    aria-label=t().einladen_gruppe_suchen()
                    prop:value=move || find.get()
                    on:input=move |e| find.set(event_target_value(&e))
                />
            </div>
        </Show>
        <ul class="list" role="radiogroup" aria-label=t().einladen_wohin()>
            {move || {
                let names = names.get();
                list.get()
                    .0
                    .into_iter()
                    .filter_map(|n| Some((n, names.get(n)?.clone())))
                    .map(|(n, name)| radio_row(name, None, Signal::derive(move || place.get() == n), move || on_pick.run(n)))
                    .collect_view()
            }}
        </ul>
        <Show when=move || list.with(|l| l.0.is_empty())>
            <p class="body muted">{t().allgemein_nichts_gefunden()}</p>
        </Show>
        <Show when=move || list.with(|l| l.1 > 0)>
            <Button label=Signal::derive(move || t().einladen_alle_zeigen(names.with(Vec::len) as u32)) tone=Tone::Text on_click=move |()| all.set(true) />
        </Show>
    }
}

/// What is done with an invitation once there is one.
type Then = Box<dyn FnOnce(Invite)>;

#[component]
pub fn Einladen(core: Core, ui: Ui) -> impl IntoView {
    let targets = StoredValue::new(targets(core));
    let whom: Vec<Who> = Who::ALL.into_iter().filter(|w| targets.with_value(|all| all.iter().any(|t| t.who == *w))).collect();
    let Some(first) = whom.first().copied() else {
        return view! { <Empty icon=IconName::Lock title=t().allgemein_einladen() text=t().einladen_niemanden() /> }.into_any();
    };
    // is there a place to choose, for whomever: then it always stands here, so that nothing moves under the finger with another tile
    let choice = targets.with_value(|all| whom.iter().any(|w| places(all, *w).len() > 1));
    let who = RwSignal::new(first);
    let there = Memo::new(move |_| targets.with_value(|all| places(all, who.get())));
    let place = RwSignal::new(there.with_untracked(|p| start_at(p, None)));
    let tapped = StoredValue::new(None::<Scope>);
    let days = RwSignal::new(HOLDS);
    let offer = move || there.with(|p| p.get(place.get()).map(|t| t.offer(days.get())));
    // the link lets one person in only
    let one = move || offer().is_some_and(|o| o.max_uses == 1);
    let sentence = move || {
        let (whom, long) = (who_words(who.get()).0, days_words(days.get()));
        match (there.with(|p| p.get(place.get()).and_then(|t| t.gruppe.clone())), one()) {
            (Some(gruppe), false) => t().einladen_satz(whom, gruppe, long),
            (None, false) => t().einladen_satz_aktion(whom, long),
            (Some(gruppe), true) => t().einladen_satz_einer(whom, gruppe, long),
            (None, true) => t().einladen_satz_aktion_einer(whom, long),
        }
    };
    // what was made here so far: who goes back to a choice hands on the same link
    let made = RwSignal::new(Vec::<(Offer, Invite)>::new());
    let ready = move || offer().and_then(|now| made.with(|all| all.iter().find(|(o, _)| *o == now).map(|(_, invite)| invite.clone())));
    let (busy, showing) = (RwSignal::new(false), RwSignal::new(false));
    // a new invitation for what is chosen, in place of the one there was
    let make = move |then: Then| {
        let Some(wanted) = untrack(offer).filter(|_| !busy.get_untracked()) else { return };
        busy.set(true);
        core.invite(wanted.clone(), move |answer| {
            // (the screen may be closed by now)
            if busy.try_set(false).is_some() {
                return;
            }
            match answer {
                Ok(invite) => {
                    let still = untrack(offer).as_ref() == Some(&wanted);
                    made.update(|all| {
                        all.retain(|(o, _)| *o != wanted);
                        all.push((wanted, invite.clone()));
                    });
                    // (something else was chosen meanwhile: this link waits until it is wanted)
                    if still {
                        then(invite);
                    }
                }
                Err(why) => ui.say(why),
            }
        });
    };
    // the invitation for what is chosen: the one there is, or a new one
    let with_link = move |then: Then| match untrack(ready) {
        Some(invite) => then(invite),
        None => make(then),
    };
    let live = Memo::new(move |_| core.read(|i| i.device.is_live()).unwrap_or(false));
    let cannot = Signal::derive(move || busy.get() || (!live.get() && ready().is_none()));
    let choose_who = move |w: Who| {
        who.set(w);
        place.set(there.with_untracked(|p| tapped.with_value(|was| start_at(p, was.as_ref()))));
    };
    let choose_place = move |n: usize| {
        tapped.set_value(there.with_untracked(|p| p.get(n).map(|t| t.scope.clone())));
        place.set(n);
    };
    // a link for one person was handed on: the next person needs an own one
    let next = move |()| {
        make(Box::new(move |_| {
            // (its QR code is to be seen: no word needed, and none over the buttons)
            if !showing.get_untracked() {
                ui.note(t().einladen_naechster_bereit());
            }
        }));
    };
    let whom = StoredValue::new(whom);
    view! {
        <div class="stack invite">
            <p class="invite-says" aria-live="polite">{sentence}</p>
            // (`ready` is only asked while the code is shown: it changes with every choice, and the form would start anew under the finger)
            {move || match showing.get().then(ready).flatten() {
                Some(invite) => {
                    let code = display_code(&invite.code);
                    view! {
                        <QrCode text=join_link(&code) label=t().beitreten_qr() />
                        <button type="button" class="invite-code code-text state" aria-label=format!("{}: {code}", t().einladen_code_kopieren()) on:click={
                            let code = code.clone();
                            move |_| copy_code(ui, code.clone())
                        }>{code.clone()}</button>
                    }
                    .into_any()
                }
                None => view! {
                    <h3 class="list-heading">{t().einladen_wer()}</h3>
                    <Tiles
                        label=t().einladen_wer()
                        options=whom.with_value(|all| all.iter().map(|w| { let (words, icon) = who_words(*w); (*w, words, Some(icon)) }).collect())
                        value=who
                        on_change=choose_who
                    />
                    <Show when=move || choice>
                        <h3 class="list-heading">{t().einladen_wohin()}</h3>
                        <Where places=there place=place on_pick=choose_place />
                    </Show>
                    <h3 class="list-heading">{t().einladen_gilt()}</h3>
                    <Tiles label=t().einladen_gilt() options=DAYS.map(|d| (d, days_words(d), None)).to_vec() value=days on_change=move |d| days.set(d) />
                }
                .into_any(),
            }}
            <Show when=move || !live.get() && ready().is_none()>
                <Banner icon=IconName::CloudOff text=t().einladen_ohne_netz() />
            </Show>
            <Show when=move || one() && ready().is_some()>
                <Button label=t().einladen_naechster() tone=Tone::Text icon=IconName::Plus disabled=Signal::derive(move || busy.get() || !live.get()) on_click=next />
            </Show>
            <div class="invite-acts" role="group">
                <IconButton icon=IconName::Clipboard label=t().einladen_link_kopieren() tone=Tone::Tonal size=Size::M disabled=cannot
                    on_click=move |()| with_link(Box::new(move |invite| hand_on(ui, &invite, Way::Copy))) />
                {move || if showing.get() && ready().is_some() {
                    view! { <IconButton icon=IconName::Pen label=t().einladen_aendern() tone=Tone::Tonal size=Size::M on_click=move |()| showing.set(false) /> }
                } else {
                    view! { <IconButton icon=IconName::Qr label=t().einladen_qr_zeigen() tone=Tone::Tonal size=Size::M disabled=cannot
                        on_click=move |()| with_link(Box::new(move |_| showing.set(true))) /> }
                }}
                <Button label=t().einladen_teilen() tone=Tone::Filled size=Size::M icon=IconName::Send busy=busy disabled=cannot
                    on_click=move |()| with_link(Box::new(move |invite| hand_on(ui, &invite, Way::Share))) />
            </div>
        </div>
    }
    .into_any()
}
