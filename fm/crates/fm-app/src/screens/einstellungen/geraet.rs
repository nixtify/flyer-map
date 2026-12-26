//! This device: whether its work is at the server, what the app knows about itself, which version it is.
use crate::{
    app::state::{Place, Ui},
    core::Core,
    screens::meldung,
    text::t,
    ui::*,
};
use leptos::prelude::*;

/// "Version 12" and "a1c91ae · 24.12.2026 19:40": what tells two builds apart, short enough for a row (the report says it in full).
fn version() -> (String, String) {
    let full = crate::diag::version();
    let mut parts = full.split(" · ");
    (parts.next().unwrap_or_default().to_string(), parts.take(2).collect::<Vec<_>>().join(" · "))
}

#[component]
pub fn Geraet(core: Core, ui: Ui) -> impl IntoView {
    let t = t();
    let sync = Memo::new(move |_| core.read(|i| (i.device.is_live(), i.device.waiting())).unwrap_or_default());
    let connected = move || if sync.get().0 { t.einstellungen_verbunden() } else { t.einstellungen_nicht_verbunden() };
    let waiting = move || match sync.get().1 {
        0 => t.einstellungen_alles_gesendet(),
        n => t.einstellungen_warten(n),
    };
    let sync_now = move || {
        fm_diag::breadcrumb("sync.now", None);
        core.with_remote(|r| r.connect(core));
        ui.note(t.einstellungen_abgleich_laeuft());
    };
    let (build, from) = version();
    view! {
        <Block heading=t.einstellungen_geraet()>
            <ul class="list">
                <li class="list-item two">
                    <span class="list-lead"><Icon name=Signal::derive(move || if sync.get().0 { IconName::CloudOk } else { IconName::CloudOff }) /></span>
                    <span class="list-text">
                        <span class="list-headline">{connected}</span>
                        <span class="list-support">{waiting}</span>
                    </span>
                    {core.is_remote().then(|| view! {
                        <span class="list-trail">
                            <IconButton icon=IconName::Sync label=t.einstellungen_abgleichen() tone=Tone::Tonal on_click=move |()| sync_now() />
                        </span>
                    })}
                </li>
                <Row headline=build support=from lead=Lead::Icon(IconName::Info) />
                <super::updates::SearchUpdates />
                <Row headline=t.navigation_diagnose() lead=Lead::Icon(IconName::Chart) on_click=move |()| ui.show(Place::Diagnose)>
                    <Icon name=IconName::Chevron />
                </Row>
                <Row headline=t.navigation_hilfe() lead=Lead::Icon(IconName::Help) on_click=move |()| ui.show(Place::Help)>
                    <Icon name=IconName::Chevron />
                </Row>
                <Show when=move || meldung::can_report(core)>
                    <Row headline=t.meldung_melden() lead=Lead::Icon(IconName::Warning) on_click=move |()| ui.show(Place::Melden)>
                        <Icon name=IconName::Chevron />
                    </Row>
                </Show>
                <Show when=move || meldung::may_read(core)>
                    <Row headline=t.meldung_liste() lead=Lead::Icon(IconName::Mailbox) on_click=move |()| ui.show(Place::Meldungen)>
                        <Icon name=IconName::Chevron />
                    </Row>
                </Show>
            </ul>
        </Block>
    }
}
