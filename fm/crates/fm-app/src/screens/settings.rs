//! Settings: few things, each said plainly.
use crate::{
    app::{
        state::Ui,
        update::{Found, Updates},
    },
    core::Core,
    model::words,
    text::t,
    ui::*,
};
use leptos::prelude::*;

#[component]
pub fn Settings(core: Core, ui: Ui) -> impl IntoView {
    // what this device keeps, not a fresh default each time the page opens
    let vibrate = RwSignal::new(crate::platform::vibration::wanted());
    let sound = RwSignal::new(crate::platform::sound_on());
    let vibrates = crate::platform::vibration::there();
    let accent = RwSignal::new(crate::ui::theme::stored_accent());
    let who =
        Memo::new(move |_| core.read(|i| (i.device.me().principal.clone(), i.device.me().access.grants.iter().map(|g| g.role).min())).unwrap_or_default());
    let live = Memo::new(move |_| core.read(|i| (i.device.is_live(), i.device.waiting())).unwrap_or((false, 0)));
    view! {
        <div class="stack">
            <div class="card stack">
                <div class="row">
                    <Avatar name=Signal::derive(move || who.get().0) />
                    <div class="grow">
                        <p class="title">{move || who.get().0}</p>
                        <p class="body muted">{move || {
                            let place = core.peek_remote(|r| r.name.clone()).unwrap_or_else(|| "Probe-Aktion auf diesem Gerät".into());
                            format!("{} · {place}", who.get().1.map(words::role).unwrap_or("Gast"))
                        }}</p>
                    </div>
                </div>
                <p class="body muted">{move || match live.get() {
                    (true, 0) => "Verbunden. Alles ist gespeichert.".to_string(),
                    (true, n) => format!("Verbunden. {n} Änderungen gehen mit dem nächsten Takt raus."),
                    (false, n) => format!("Nicht verbunden. {n} Änderungen warten auf dem Gerät."),
                }}</p>
                <Button
                    label=Signal::derive(move || if core.is_remote() { "Andere Aktion wählen".to_string() } else { "Andere Rolle ausprobieren".to_string() })
                    tone=Tone::Tonal
                    icon=IconName::Swap
                    on_click=move |()| crate::screens::topbar::run_cmd(core, ui, crate::model::search::Cmd::Leave)
                />
            </div>
            <AktionName core=core ui=ui />
            <crate::screens::vorlage::Vorlage core=core ui=ui />
            <Show when=move || core.is_remote() && crate::core::passkey::available()>
                <Button
                    label="Passkey für dieses Gerät anlegen"
                    tone=Tone::Tonal
                    icon=IconName::Lock
                    on_click=move |()| {
                        leptos::task::spawn_local(async move {
                            match crate::core::passkey::add().await {
                                Ok(()) => ui.note("Passkey angelegt. Ab jetzt geht die Anmeldung ohne Passwort."),
                                Err(e) => ui.say(e),
                            }
                        })
                    }
                />
            </Show>
            <h3 class="title-s">"Design"</h3>
            <Choice label="Design" tonal=true options=vec![(Theme::System, "Wie Gerät", None), (Theme::Light, "Hell", Some(IconName::Sun)), (Theme::Dark, "Dunkel", Some(IconName::Moon))] value=ui.theme on_change=move |t| ui.theme.set(t) />
            <h3 class="title-s">"Akzentfarbe"</h3>
            <div class="accents" data-row="" role="radiogroup" aria-label="Akzentfarbe">
                {crate::ui::theme::ACCENTS
                    .into_iter()
                    .map(|(name, hue)| {
                        let style = hue.map_or_else(|| "--sw: #006b56".to_string(), |h| format!("--sw: hsl({h} 80% 30%)"));
                        view! {
                            <button
                                type="button"
                                class="accent-swatch state"
                                role="radio"
                                style=style
                                aria-label=name
                                title=name
                                aria-checked=move || (accent.get() == hue).to_string()
                                on:click=move |_| {
                                    accent.set(hue);
                                    crate::ui::theme::apply_accent(hue);
                                }
                            ></button>
                        }
                    })
                    .collect_view()}
                <label class="accent-swatch own state" title="Eigene Farbe" aria-checked=move || accent.get().is_some_and(|h| !crate::ui::theme::ACCENTS.iter().any(|(_, x)| *x == Some(h))).to_string()>
                    <span class="sr-only">"Eigene Farbe"</span>
                    <Icon name=IconName::Palette />
                    <input
                        type="color"
                        aria-label="Eigene Farbe"
                        on:input=move |e| {
                            if let Some(h) = crate::ui::theme::hue_of(&event_target_value(&e)) {
                                accent.set(Some(h));
                                crate::ui::theme::apply_accent(Some(h));
                            }
                        }
                    />
                </label>
            </div>
            <ul class="list">
                <Switch
                    label="Linke Hand"
                    support="Die Leiste beim Markieren liegt links unter dem Daumen"
                    on=ui.left_hand
                    on_change=move |v: bool| {
                        ui.left_hand.set(v);
                        crate::platform::keep("fm-hand", if v { "left" } else { "right" });
                    }
                />
                {vibrates
                    .then(|| {
                        view! {
                            <Switch
                                label="Vibration"
                                support="Ein kurzes Zeichen bei jedem gesetzten Haus"
                                on=vibrate
                                on_change=move |v: bool| {
                                    vibrate.set(v);
                                    crate::platform::vibration::set_wanted(v);
                                }
                            />
                        }
                    })}
                <Switch
                    label="Ton"
                    support=if vibrates { "Ein leiser Ton bei jedem gesetzten Haus" } else { "Ein leiser Ton bei jedem gesetzten Haus (dieses Gerät kann nicht vibrieren)" }
                    on=sound
                    on_change=move |v: bool| {
                        sound.set(v);
                        crate::platform::set_sound(v);
                    }
                />
                {crate::platform::can_keep_awake().then(|| view! {
                    <Switch
                        label="Bildschirm anlassen"
                        support="Beim Markieren geht der Bildschirm nicht aus"
                        on=ui.awake
                        on_change=move |v: bool| {
                            ui.awake.set(v);
                            crate::platform::set_awake_wanted(v);
                        }
                    />
                })}
                <Show when=move || core.is_remote()>
                    <Switch
                        label="Straßenkarte"
                        support="Die Karte von OpenStreetMap unter den Gebieten"
                        on=ui.basemap
                        on_change=move |v: bool| {
                            ui.basemap.set(v);
                            crate::platform::set_basemap_wanted(v);
                        }
                    />
                </Show>
            </ul>
            <Show when=move || core.is_remote()>
                <Button label="Jetzt abgleichen" tone=Tone::Tonal icon=IconName::Sync on_click=move |()| {
                    fm_diag::breadcrumb("sync.now", None);
                    core.with_remote(|r| r.connect(core));
                    ui.note("Abgleich gestartet");
                } />
            </Show>
            <ul class="list" aria-label="Mehr">
                <Row headline=t().navigation_hilfe() lead=Lead::Icon(IconName::Help) on_click=move |()| ui.show(crate::app::state::Place::Help) />
                <Show when=move || crate::screens::meldung::can_report(core)>
                    <Row headline=crate::text::t().meldung_melden() lead=Lead::Icon(IconName::Warning) on_click=move |()| ui.show(crate::screens::meldung::fault(core)) />
                    <Row headline=crate::text::t().meldung_idee_einreichen() lead=Lead::Icon(IconName::Message) on_click=move |()| ui.show(crate::screens::meldung::idea(core)) />
                </Show>
                <Show when=move || crate::screens::meldung::may_read(core)>
                    <Row headline=crate::text::t().meldung_liste() lead=Lead::Icon(IconName::Mailbox) on_click=move |()| ui.show(crate::app::state::Place::Meldungen) />
                </Show>
                <SearchUpdates />
                <Row headline="Diagnose" support=crate::diag::version() lead=Lead::Icon(IconName::Chart) on_click=move |()| ui.show(crate::app::state::Place::Diagnose) />
            </ul>
        </div>
    }
}

/// The name of the Aktion, renamed by who manages it (P3).
#[component]
fn AktionName(core: Core, ui: Ui) -> impl IntoView {
    let may = core
        .peek(|i| {
            let me = i.device.me().access.clone();
            core.peek_remote(|r| crate::core::directory::may_manage(&me, &r.org, Some(&r.aktion))).unwrap_or(false)
        })
        .unwrap_or(false);
    let name = RwSignal::new(core.peek_remote(|r| r.name.clone()).unwrap_or_default());
    let editing = RwSignal::new(false);
    let draft = RwSignal::new(String::new());
    let save = move || {
        let new = draft.get_untracked().trim().to_string();
        let Some(id) = core.peek_remote(|r| r.aktion.clone()) else { return };
        editing.set(false);
        leptos::task::spawn_local(async move {
            match crate::core::directory::rename_aktion(&id, &new).await {
                Ok(()) => {
                    core.with_remote(|r| r.name = new.clone());
                    name.set(new);
                    ui.note("Aktion umbenannt");
                }
                Err(e) => ui.say(e),
            }
        });
    };
    view! {
        <Show when=move || may>
            <ul class="list" aria-label="Aktion">
                <Row headline="Aktion" support=Signal::derive(move || name.get()) lead=Lead::Icon(IconName::Flag) on_click=move |()| {
                    draft.set(name.get_untracked());
                    editing.set(true);
                } />
            </ul>
            <Dialog open=editing title="Aktion umbenennen" on_close=move |()| editing.set(false) body=move || view! { <TextField label="Name" value=draft on_input=move |v| draft.set(v) max=80u32 on_enter=move |()| save() /> }>
                <Button label="Abbrechen" tone=Tone::Text on_click=move |()| editing.set(false) />
                <Button label="Speichern" tone=Tone::Filled disabled=Signal::derive(move || draft.with(|d| d.trim().is_empty())) on_click=move |()| save() />
            </Dialog>
        </Show>
    }
}

/// Look for a newer version now (it comes by itself too, `app/update.rs`). Not where the browser keeps no version on the device: there every
/// start is the newest.
#[component]
fn SearchUpdates() -> impl IntoView {
    let updates = use_context::<Updates>().filter(|_| crate::platform::worker::there());
    let looking = RwSignal::new(false);
    updates.map(|updates| {
        let look = move |()| {
            if looking.get_untracked() {
                return;
            }
            looking.set(true);
            leptos::task::spawn_local(async move {
                updates.look_now().await;
                // the settings may be closed by now
                let _ = looking.try_set(false);
            });
        };
        updates.found.set(None);
        let found = Signal::derive(move || {
            updates.found.get().map_or_else(String::new, |found| match found {
                Found::Newest => t().update_aktuell(),
                Found::Loading => t().update_laedt(),
                Found::There => t().update_da(),
                Found::Typing => t().update_wartet_text(),
                Found::Reporting => t().update_wartet_meldung(),
                Found::Full => t().update_wartet_platz(),
                Found::Broken => t().update_abgebrochen(),
                Found::NoAnswer => t().update_kein_netz(),
            })
        });
        view! {
            <Row headline=t().update_suchen() support=found lead=Lead::Icon(IconName::Download) on_click=look>
                {move || looking.get().then(|| view! { <Loading size=LoadingSize::Small /> })}
            </Row>
        }
    })
}
