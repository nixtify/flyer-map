//! The first setup (docs/ARCHITEKTUR.md §4.6), in place of signing in while there is no Organisation: first the secrets, if the deployment lacks
//! them, then one form for everything else.
use crate::{
    core::setup::{self, Entered, Secrets},
    text::t,
    ui::*,
};
use leptos::{prelude::*, task::spawn_local};

/// The Worker this page comes from: the first part of its address, as in `https://<worker>.<account>.workers.dev`.
fn worker() -> String {
    let host = window().location().hostname().unwrap_or_default();
    host.split('.').next().unwrap_or_default().to_string()
}

/// `on_done`: the person is signed in as the owner.
#[component]
pub fn Einrichten(missing: Vec<String>, #[prop(into)] on_done: Callback<()>) -> impl IntoView {
    let missing = RwSignal::new(missing);
    view! {
        <section class="start-card">
            <h2 class="title-l">{t().einrichten_titel()}</h2>
            {move || if missing.with(Vec::is_empty) {
                view! { <Formular on_done=on_done /> }.into_any()
            } else {
                view! { <Schluessel missing=missing /> }.into_any()
            }}
        </section>
    }
}

/// The secrets the deployment lacks, made here, to copy to Cloudflare.
#[component]
fn Schluessel(missing: RwSignal<Vec<String>>) -> impl IntoView {
    let (busy, late) = (RwSignal::new(false), RwSignal::new(None::<String>));
    let names = missing.get_untracked();
    let secrets = setup::secrets();
    let rows = secrets.clone().map(|s: Secrets| names.iter().filter_map(|n| Some((n.clone(), s.value(n)?))).collect::<Vec<_>>()).unwrap_or_default();
    let key = secrets.filter(|_| names.iter().any(|n| n == "SETUP_KEY_SHA256")).map(|s| s.setup_key);
    let next = move |()| {
        busy.set(true);
        spawn_local(async move {
            match setup::ask().await {
                Some(s) if s.open && !s.missing.is_empty() => {
                    late.try_set(Some(t().einrichten_fehlt_noch(s.missing.join(", "))));
                }
                Some(s) if s.open => {
                    missing.try_set(Vec::new());
                }
                Some(_) => {
                    late.try_set(Some(t().einrichten_schon_fertig()));
                }
                None => {
                    late.try_set(Some(t().einrichten_keine_antwort()));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <List heading=t().einrichten_eintragen()>
            {rows.into_iter().map(|(name, value)| view! { <Copied headline=name value=value.clone() support=value /> }).collect_view()}
        </List>
        <span class="field-help">{t().einrichten_ort(worker())}</span>
        {key.map(|k| view! {
            <List heading=t().einrichten_dein_schluessel()>
                <Copied headline=k.clone() value=k support=t().einrichten_aufheben() />
            </List>
        })}
        {move || late.get().map(|text| view! { <Banner icon=IconName::Warning text=text kind=BannerKind::Quiet /> })}
        <div class="button-row" data-row="">
            <Button label=t().einrichten_cloudflare() tone=Tone::Text on_click=move |()| {
                let _ = window().open_with_url_and_target_and_features("https://dash.cloudflare.com/", "_blank", "noopener");
            } />
            <Button label=t().einrichten_weiter() tone=Tone::Filled busy=busy on_click=next />
        </div>
    }
}

/// A row that copies its value; the mark at its end says that it did. No icon in front: the names have to be typed at Cloudflare, so they have to
/// be seen whole on a phone.
#[component]
fn Copied(headline: String, value: String, support: String) -> impl IntoView {
    let done = RwSignal::new(false);
    view! {
        <Row
            headline=headline
            support=support
            on_click=move |()| {
                crate::platform::copy(value.clone(), move |ok| {
                    done.try_set(ok);
                })
            }
        >
            {move || view! { <Icon name=if done.get() { IconName::Check } else { IconName::Clipboard } /> }}
        </Row>
    }
}

#[component]
fn Formular(on_done: Callback<()>) -> impl IntoView {
    let text = || RwSignal::new(String::new());
    let key = RwSignal::new(setup::made().map(|s| s.setup_key).unwrap_or_default());
    let (organisation, aktion, handle, password, again) = (text(), text(), text(), text(), text());
    let (busy, error) = (RwSignal::new(false), RwSignal::new(None::<String>));
    let differs = Signal::derive(move || again.with(|a| !a.is_empty()) && again.get() != password.get());
    let empty = Signal::derive(move || [key, organisation, aktion, handle, password, again].iter().any(|s| s.with(|v| v.trim().is_empty())));
    let go = move || {
        if empty.get_untracked() || differs.get_untracked() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let of = |s: RwSignal<String>| s.get_untracked().trim().to_string();
        let entered = Entered { key: of(key), organisation: of(organisation), aktion: of(aktion), handle: of(handle), password: password.get_untracked() };
        spawn_local(async move {
            match setup::create(entered).await {
                Ok(()) => on_done.run(()),
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <TextField label=t().einrichten_schluessel() value=key on_input=move |v| key.set(v) max=200u32 />
        <TextField label=t().einrichten_organisation() value=organisation on_input=move |v| organisation.set(v) max=80u32 />
        <TextField label=t().einrichten_aktion() value=aktion on_input=move |v| aktion.set(v) max=80u32 />
        <h3 class="list-heading">{t().einrichten_konto()}</h3>
        <TextField label=t().einrichten_anmeldename() value=handle on_input=move |v| handle.set(v) max=40u32 />
        <TextField label=t().einrichten_passwort() value=password on_input=move |v| password.set(v) kind="password" max=200u32 help=Signal::derive(|| t().einrichten_passwort_hilfe()) />
        <TextField
            label=t().einrichten_passwort_nochmal()
            value=again
            on_input=move |v| again.set(v)
            kind="password"
            max=200u32
            on_enter=move |()| go()
            bad=differs
            help=Signal::derive(move || if differs.get() { t().einrichten_verschieden() } else { String::new() })
        />
        {move || error.get().map(|text| view! { <Banner icon=IconName::Warning text=text kind=BannerKind::Error /> })}
        <Button
            label=t().einrichten_titel()
            tone=Tone::Filled
            size=Size::M
            block=true
            busy=busy
            disabled=Signal::derive(move || empty.get() || differs.get())
            on_click=move |()| go()
        />
    }
}
