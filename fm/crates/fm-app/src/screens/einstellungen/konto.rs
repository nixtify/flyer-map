//! Who the person is here and what they may do about it. On a desktop, which has no menu of tiles, the way to the Aktion stands here.
use crate::{
    app::state::{Form, Place, Ui},
    core::{directory, passkey, Core},
    model::{overview, words},
    text::t,
    ui::*,
};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;

/// The name the person signed in with; in the try-out, the one of the persona. (The device itself knows only an id.)
fn my_name(core: Core) -> String {
    let me = core.peek(|i| i.device.me().principal.clone()).unwrap_or_default();
    if core.is_remote() {
        return directory::last().filter(|(_, m)| m.id == me).map(|(_, m)| m.name).unwrap_or_default();
    }
    let people = core.people(PeopleAsk::List).map(|p| p.people).unwrap_or_default();
    people.into_iter().find(|p| p.principal == me).map(|p| p.name).unwrap_or_default()
}

#[component]
pub fn Konto(core: Core, ui: Ui) -> impl IntoView {
    let t = t();
    let role = Memo::new(move |_| core.read(|i| overview::strongest(i.device.me().access.grants.iter().map(|g| g.role))).flatten());
    let name = StoredValue::new(my_name(core));
    let place = core.peek_remote(|r| r.name.clone()).unwrap_or_else(|| t.einstellungen_probe());
    let runs = Memo::new(move |_| core.read(|i| crate::app::rights::may_run_aktion(&i.device, crate::core::now())).unwrap_or(false));
    let add_passkey = move || {
        leptos::task::spawn_local(async move {
            match passkey::add().await {
                Ok(()) => ui.note(t.einstellungen_passkey_da()),
                Err(e) => ui.say(e),
            }
        })
    };
    view! {
        <Block heading=t.einstellungen_konto()>
            <ul class="list">
                <li class="list-item two">
                    <Avatar name=name.get_value() />
                    <span class="list-text">
                        <span class="list-headline">{name.get_value()}</span>
                        <span class="list-support">{move || format!("{} · {place}", role.get().map(words::role).map_or_else(|| t.einstellungen_gast(), String::from))}</span>
                    </span>
                </li>
                <Show when=move || runs.get() && ui.form.get() == Form::Desktop>
                    <Row headline=t.navigation_aktion() lead=Lead::Icon(IconName::Shield) on_click=move |()| ui.show(Place::Aktion)>
                        <Icon name=IconName::Chevron />
                    </Row>
                </Show>
                {(core.is_remote() && passkey::available()).then(|| view! {
                    <Row headline=t.einstellungen_passkey() lead=Lead::Icon(IconName::Lock) on_click=move |()| add_passkey() />
                })}
                <Row
                    headline=if core.is_remote() { t.einstellungen_andere_aktion() } else { t.einstellungen_andere_rolle() }
                    lead=Lead::Icon(IconName::Swap)
                    on_click=move |()| crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::Leave)
                />
            </ul>
        </Block>
    }
}
