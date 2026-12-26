//! Inviting (FEATURES.md P5): on one screen (`Place::Invite`) whom, where to and how long the link holds, all of it to be seen and set
//! beforehand, so that who changes nothing only shares; on the next (`Place::InviteQr`) the QR code. The link is made when it is first needed
//! (shared, copied, shown), once per choice (`app/inviting.rs`).
use super::teilen::{copy_code, hand_on, Way};
use crate::{
    app::{
        inviting::Inviting,
        state::{Place, Ui},
    },
    core::Core,
    model::einladen::{shown, Target, Who, DAYS, SEARCH_FROM},
    platform::join_link,
    screens::access::radio_row,
    text::t,
    ui::*,
};
use fm_protocol::display_code;
use leptos::prelude::*;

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

/// The choice in one sentence. (Room for two lines, `.invite-says`.)
#[component]
fn Says(inviting: Inviting) -> impl IntoView {
    let sentence = move || {
        if inviting.is_abhollink() {
            return t().einladen_satz_abhollink();
        }
        let (whom, long) = (who_words(inviting.who.get()).0, days_words(inviting.days.get()));
        match (inviting.target().and_then(|t| t.gruppe), inviting.for_one()) {
            (Some(gruppe), false) => t().einladen_satz(whom, gruppe, long),
            (None, false) => t().einladen_satz_aktion(whom, long),
            (Some(gruppe), true) => t().einladen_satz_einer(whom, gruppe, long),
            (None, true) => t().einladen_satz_aktion_einer(whom, long),
        }
    };
    view! { <p class="invite-says" aria-live="polite">{sentence}</p> }
}

/// What both screens end with: a link for the next person where one lets in one only, and that it takes a network.
#[component]
fn After(core: Core, ui: Ui, inviting: Inviting, #[prop(into)] live: Signal<bool>) -> impl IntoView {
    let next = move |()| {
        inviting.make(
            core,
            ui,
            Box::new(move |_| {
                // (its QR code is to be seen: no word needed)
                if ui.place.with_untracked(|p| *p == Some(Place::Invite)) {
                    ui.note(t().einladen_naechster_bereit());
                }
            }),
        );
    };
    view! {
        <Show when=move || inviting.for_one() && inviting.ready().is_some()>
            <Button label=t().einladen_naechster() tone=Tone::Text icon=IconName::Plus disabled=Signal::derive(move || inviting.busy.get() || !live.get()) on_click=next />
        </Show>
        <Show when=move || !live.get() && inviting.ready().is_none()>
            <Banner icon=IconName::CloudOff text=t().einladen_ohne_netz() />
        </Show>
    }
}

fn is_live(core: Core) -> Memo<bool> {
    Memo::new(move |_| core.read(|i| i.device.is_live()).unwrap_or(false))
}

/// Its link handed on, one way or the other.
fn hand(core: Core, ui: Ui, way: Way) -> Act {
    let (icon, label) = match way {
        Way::Share => (IconName::Send, t().einladen_teilen()),
        Way::Copy => (IconName::Clipboard, t().einladen_link_kopieren()),
    };
    Act::new(icon, label, move || ui.inviting.with_link(core, ui, Box::new(move |invite| hand_on(ui, &invite, way))))
}

#[component]
pub fn Einladen(core: Core, ui: Ui) -> impl IntoView {
    let inviting = ui.inviting;
    inviting.open(core);
    let whom = untrack(|| inviting.whom());
    if whom.is_empty() {
        return view! { <Empty icon=IconName::Lock title=t().allgemein_einladen() text=t().einladen_niemanden() /> }.into_any();
    }
    let there = Memo::new(move |_| inviting.there());
    let live = is_live(core);
    let cannot = Signal::derive(move || inviting.busy.get() || (!live.get() && inviting.ready().is_none()));
    let show_qr = move || inviting.with_link(core, ui, Box::new(move |_| ui.show(Place::InviteQr)));
    let acts = vec![
        hand(core, ui, Way::Copy).disabled(cannot),
        Act::new(IconName::Qr, t().einladen_qr_zeigen(), show_qr).disabled(cannot),
        hand(core, ui, Way::Share).disabled(cannot),
    ];
    let tiles = whom.into_iter().map(|w| {
        let (words, icon) = who_words(w);
        (w, words, Some(icon))
    });
    view! {
        <div class="stack invite">
            <Says inviting=inviting />
            <h3 class="list-heading">{t().einladen_wer()}</h3>
            <Tiles label=t().einladen_wer() options=tiles.collect() value=inviting.who on_change=move |w| inviting.choose_who(w) />
            {untrack(|| inviting.has_places()).then(|| view! {
                <h3 class="list-heading">{t().einladen_wohin()}</h3>
                <Where places=there place=inviting.place on_pick=move |n| inviting.choose_place(n) />
            })}
            <Show when=move || !inviting.is_abhollink()>
                <h3 class="list-heading">{t().einladen_gilt()}</h3>
                <Tiles label=t().einladen_gilt() options=DAYS.map(|d| (d, days_words(d), None)).to_vec() value=inviting.days on_change=move |d| inviting.days.set(d) />
            </Show>
            <After core=core ui=ui inviting=inviting live=live />
        </div>
        <Acts acts=Signal::stored(acts) />
    }
    .into_any()
}

/// The QR code of the link and its short code, to be held out to somebody.
#[component]
pub fn EinladenQr(core: Core, ui: Ui) -> impl IntoView {
    let inviting = ui.inviting;
    // no link any more (the invitation was withdrawn in the list beside it): back to the choice
    Effect::new(move |_| {
        if inviting.ready().is_none() {
            ui.show(Place::Invite);
        }
    });
    let code = move || inviting.ready().map(|invite| display_code(&invite.code));
    view! {
        <div class="stack invite invite-qr">
            <Says inviting=inviting />
            {move || code().map(|code| {
                let copied = code.clone();
                view! {
                    <QrCode text=join_link(&code) label=t().beitreten_qr() />
                    <button type="button" class="invite-code code-text state" aria-label=format!("{}: {code}", t().einladen_code_kopieren()) on:click=move |_| copy_code(ui, copied.clone())>{code.clone()}</button>
                }
            })}
            <After core=core ui=ui inviting=inviting live=is_live(core) />
        </div>
        <Acts acts=Signal::stored(vec![hand(core, ui, Way::Copy), hand(core, ui, Way::Share)]) />
    }
}
