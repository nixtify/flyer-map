//! The link of a Gruppe: for everybody who shall be a Member there. The directory shows a code once, so another device has to renew it to have one.
use super::{day, Seite};
use crate::{
    app::state::Teil,
    model::{
        einladen::{HOLDS, MANY},
        gruppe,
    },
    platform::join_link,
    screens::beitreten::teilen::{hand_on, ShortCode, Way},
    text::t,
    ui::*,
};
use fm_protocol::{display_code, Offer, PeopleAsk};
use fm_rights::Role;
use leptos::prelude::*;

#[component]
pub fn Link(seite: Seite) -> impl IntoView {
    let (core, ui) = (seite.core, seite.ui);
    let link = Memo::new(move |_| seite.link());
    let busy = RwSignal::new(false);
    let live = Memo::new(move |_| core.read(|i| i.device.is_live()).unwrap_or(false));
    let make = move || {
        let Some(scope) = seite.scope() else { return };
        busy.set(true);
        core.invite(Offer { role: Role::Member, scope, label: String::new(), valid_days: HOLDS, max_uses: MANY }, move |made| {
            // (the page may be closed by now)
            if busy.try_set(false).is_none() {
                if let Err(why) = made {
                    ui.say(why);
                }
            }
        });
    };
    let hand = move |way: Way| {
        if let Some(invite) = link.get_untracked() {
            hand_on(ui, &invite, way);
        }
    };
    let acts = Signal::derive(move || {
        let cannot = Signal::derive(move || busy.get() || !live.get());
        let renew = Act::new(IconName::Repeat, t().gruppe_link_erneuern(), move || seite.show(Teil::LinkNeu)).disabled(cannot);
        match link.get() {
            None => vec![Act::new(IconName::Plus, t().gruppe_link_machen(), make).words(t().gruppe_link_machen()).disabled(cannot)],
            Some(i) if i.code.is_empty() => vec![renew.words(t().gruppe_erneuern())],
            Some(_) => vec![
                renew,
                Act::new(IconName::Clipboard, t().einladen_link_kopieren(), move || hand(Way::Copy)),
                Act::new(IconName::Send, t().einladen_teilen(), move || hand(Way::Share)),
            ],
        }
    });
    let shown = move || match link.get() {
        None => view! { <Empty icon=IconName::Link title=t().gruppe_link_leer() /> }.into_any(),
        Some(invite) => {
            let known = !invite.code.is_empty();
            let code = display_code(&invite.code);
            view! {
                {known.then(|| view! {
                    <QrCode text=join_link(&code) label=t().beitreten_qr() />
                    <ShortCode ui=ui code=code.clone() />
                })}
                <ul class="list">
                    <Row headline=t().gruppe_gueltig_bis() support=day(invite.not_after) lead=Lead::Icon(IconName::Later) />
                    {(!known).then(|| view! { <Row headline=t().gruppe_link_woanders() lead=Lead::Icon(IconName::Lock) /> })}
                </ul>
            }
            .into_any()
        }
    };
    view! {
        <div class="stack invite invite-qr">
            {shown}
            <Show when=move || !live.get()><Banner icon=IconName::CloudOff text=t().einladen_ohne_netz() /></Show>
        </div>
        <Acts acts=acts />
    }
}

/// Another code for the link that went to the wrong people; and everybody back in by the new one, if that is wanted.
#[component]
pub fn Erneuern(seite: Seite) -> impl IntoView {
    let (rejoin, busy) = (RwSignal::new(false), RwSignal::new(false));
    let link = Memo::new(move |_| seite.link().map(|i| i.id));
    let me = seite.core.peek(|i| i.device.me().principal.clone()).unwrap_or_default();
    let members = move || {
        let id = seite.id.get_value();
        seite.members().iter().filter(|p| p.principal != me && gruppe::role_in(p, &id) == Some(Role::Member)).count() as u32
    };
    let renew = move || {
        let Some(id) = link.get_untracked() else { return };
        seite.ui.inviting.forget(&id);
        busy.set(true);
        // (until the answer is there the code to be seen is the old one)
        let ui = seite.ui;
        seite.core.change_people(vec![PeopleAsk::Renew { id, valid_days: None, rejoin: rejoin.get_untracked() }], move |done| {
            // (the page may be closed by now; that it was refused is still said)
            let closed = busy.try_set(false).is_some();
            match done {
                Ok(()) if closed => {}
                Ok(()) => seite.leave(|teil| *teil == Teil::LinkNeu),
                Err(why) => ui.say(why),
            }
        });
    };
    let acts = Signal::derive(move || {
        let act = |_| Act::new(IconName::Repeat, t().gruppe_link_erneuern(), renew).words(t().gruppe_erneuern()).disabled(busy);
        link.get().map(act).into_iter().collect::<Vec<_>>()
    });
    view! {
        <div class="stack">
            <ul class="list full">
                <Row headline=t().gruppe_alter_link() lead=Lead::Icon(IconName::Link) />
                {seite.may_manage().then(|| view! {
                    <Switch label=t().gruppe_alle_neu() support=Signal::derive(move || t().gruppe_alle_neu_wer(members())) icon=IconName::Users on=rejoin on_change=move |v| rejoin.set(v) />
                })}
            </ul>
        </div>
        <Acts acts=acts />
    }
}
