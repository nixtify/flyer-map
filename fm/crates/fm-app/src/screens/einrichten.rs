//! The first setup (docs/ARCHITEKTUR.md §4.6), in place of signing in while there is no Organisation: first the secrets, if the deployment lacks
//! them, then one form for everything else.
use crate::{
    core::setup::{self, Entered, Refused},
    text::t,
    ui::*,
};
use fm_identity::account::{clean_handle, password_fits, PASSWORD_MAX, PASSWORD_MIN};
use leptos::{prelude::*, task::spawn_local};

/// Where at Cloudflare the secrets go. The Worker's name is in its own address, `https://<worker>.<account>.workers.dev`; not in one of the
/// owner's.
fn place() -> String {
    let host = window().location().hostname().unwrap_or_default();
    match host.split_once('.') {
        Some((worker, rest)) if rest.ends_with("workers.dev") => t().einrichten_ort(worker),
        _ => t().einrichten_ort_ohne_name(),
    }
}

/// `on_done`: it is set up; the start looks again who is there.
#[component]
pub fn Einrichten(missing: Vec<String>, #[prop(into)] on_done: Callback<()>) -> impl IntoView {
    let missing = RwSignal::new(missing);
    let secrets_first = Memo::new(move |_| missing.with(|m| !m.is_empty()));
    view! {
        <section class="start-card">
            <h2 class="title-l">{t().einrichten_titel()}</h2>
            {move || if secrets_first.get() {
                view! { <Schluessel missing=missing on_done=on_done /> }.into_any()
            } else {
                view! { <Formular on_done=on_done /> }.into_any()
            }}
        </section>
    }
}

/// The secrets the deployment lacks, made here, to copy to Cloudflare. What has arrived there leaves the list.
#[component]
fn Schluessel(missing: RwSignal<Vec<String>>, on_done: Callback<()>) -> impl IntoView {
    let (busy, late) = (RwSignal::new(false), RwSignal::new(None::<String>));
    let copied = RwSignal::new(None::<Copy>);
    let Some(secrets) = missing.with_untracked(|m| setup::secrets(m)) else {
        return view! { <Banner icon=IconName::Warning text=t().einrichten_kein_zufall() kind=BannerKind::Error /> }.into_any();
    };
    let key = secrets.setup_key.clone();
    // one message at a time: copying takes back what was said about the last look at the server
    let fresh = Callback::new(move |()| late.set(None));
    let rows = move || missing.with(|m| m.iter().filter_map(|name| Some((name.clone(), secrets.value(name)?))).collect::<Vec<_>>());
    let next = move |()| {
        busy.set(true);
        late.set(None);
        spawn_local(async move {
            match setup::ask().await {
                Some(s) if s.open => {
                    late.try_set((!s.missing.is_empty()).then(|| t().einrichten_fehlt_noch()));
                    missing.try_set(s.missing);
                }
                Some(_) => on_done.run(()),
                None => {
                    late.try_set(Some(t().einrichten_keine_antwort()));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <div>
            <h3 class="list-heading">{t().einrichten_eintragen()}</h3>
            <p class="body muted setup-place">{place()}</p>
            <ul class="list">
                {move || rows().into_iter().map(|(name, value)| view! { <Copied headline=name value=value.clone() support=value copied=copied on_copy=fresh /> }).collect_view()}
            </ul>
        </div>
        {key.map(|k| view! {
            <div>
                <h3 class="list-heading">{t().einrichten_dein_schluessel()}</h3>
                <ul class="list">
                    <Copied headline=k.clone() value=k support=t().einrichten_aufheben() copied=copied on_copy=fresh />
                </ul>
            </div>
        })}
        <span class="sr-only" role="status">{move || copied.with(|c| c.as_ref().is_some_and(|c| c.worked)).then(|| t().einrichten_kopiert())}</span>
        {move || copied.get().filter(|c| !c.worked).map(|c| view! {
            <Banner icon=IconName::Warning text=t().einrichten_kopieren_ging_nicht() kind=BannerKind::Quiet />
            <p class="body setup-value">{c.value}</p>
        })}
        {move || late.get().map(|text| view! { <Banner icon=IconName::Warning text=text kind=BannerKind::Quiet /> })}
        <div class="button-row" data-row="">
            <Button label=t().einrichten_cloudflare() tone=Tone::Text on_click=move |()| {
                let _ = window().open_with_url_and_target_and_features("https://dash.cloudflare.com/", "_blank", "noopener");
            } />
            <Button label=t().einrichten_weiter() tone=Tone::Filled busy=busy on_click=next />
        </div>
    }
    .into_any()
}

/// The last value a person wanted to copy, and whether the browser did.
#[derive(Clone, PartialEq)]
struct Copy {
    value: String,
    worked: bool,
}

/// A row that copies its value; the one copied last has the mark. No icon in front: the names have to be typed at Cloudflare, so they have to be
/// seen whole on a phone.
#[component]
fn Copied(headline: String, value: String, support: String, copied: RwSignal<Option<Copy>>, on_copy: Callback<()>) -> impl IntoView {
    let mine = value.clone();
    let here = Memo::new(move |_| copied.with(|c| c.as_ref().is_some_and(|c| c.worked && c.value == mine)));
    view! {
        <Row
            headline=headline
            support=support
            on_click=move |()| {
                let value = value.clone();
                on_copy.run(());
                crate::platform::copy(value.clone(), move |worked| {
                    copied.try_set(Some(Copy { value, worked }));
                })
            }
        >
            <span class="sr-only">{t().einrichten_kopieren()}</span>
            {move || view! { <Icon name=if here.get() { IconName::Check } else { IconName::Clipboard } /> }}
        </Row>
    }
}

#[component]
fn Formular(on_done: Callback<()>) -> impl IntoView {
    let text = || RwSignal::new(String::new());
    let key = RwSignal::new(setup::made().setup_key.unwrap_or_default());
    let (organisation, aktion, handle, password, again) = (text(), text(), text(), text(), text());
    let (busy, refused) = (RwSignal::new(false), RwSignal::new(None::<Refused>));
    // the fields say what is wrong with them from the first try on, not while they are being filled in
    let tried = RwSignal::new(false);
    let is = move |r: Refused| refused.get() == Some(r);
    let empty = Signal::derive(move || [key, organisation, aktion, handle, password, again].iter().any(|s| s.with(|v| v.trim().is_empty())));
    let wrong_key = Signal::derive(move || is(Refused::WrongKey));
    let wrong_handle = Signal::derive(move || is(Refused::HandleTaken) || tried.get() && handle.with(|h| clean_handle(h).is_none()));
    // (the server leaves out spaces around a password, here and when signing in)
    let wrong_password = Signal::derive(move || tried.get() && password.with(|p| !password_fits(p.trim())));
    let differs = Signal::derive(move || tried.get() && again.with(|a| password.with(|p| a.trim() != p.trim())));
    // typing takes back what the server said
    let typed = move |field: RwSignal<String>| {
        move |v: String| {
            refused.set(None);
            field.set(v);
        }
    };
    let go = move || {
        if empty.get_untracked() || busy.get_untracked() {
            return;
        }
        refused.set(None);
        tried.set(true);
        if wrong_handle.get_untracked() || wrong_password.get_untracked() || differs.get_untracked() {
            return;
        }
        busy.set(true);
        let of = |s: RwSignal<String>| s.get_untracked().trim().to_string();
        let entered = Entered { key: of(key), organisation: of(organisation), aktion: of(aktion), handle: of(handle), password: of(password) };
        spawn_local(async move {
            match setup::create(entered).await {
                Ok(()) => on_done.run(()),
                Err(why) => {
                    refused.try_set(Some(why));
                }
            }
            busy.try_set(false);
        });
    };
    let form = move || {
        view! {
            <TextField
                label=t().einrichten_schluessel()
                value=key
                on_input=typed(key)
                exact=true
                max=200u32
                bad=wrong_key
                help=Signal::derive(move || {
                    if wrong_key.get() { t().einrichten_schluessel_falsch() } else if key.with(String::is_empty) { t().einrichten_schluessel_verloren() } else { String::new() }
                })
            />
            <TextField label=t().einrichten_organisation() value=organisation on_input=typed(organisation) max=80u32 />
            <TextField label=t().einrichten_aktion() value=aktion on_input=typed(aktion) max=80u32 />
            <h3 class="list-heading setup-account">{t().einrichten_konto()}</h3>
            <TextField
                label=t().einrichten_anmeldename()
                value=handle
                on_input=typed(handle)
                exact=true
                autocomplete="username"
                max=40u32
                bad=wrong_handle
                help=Signal::derive(move || if is(Refused::HandleTaken) { t().einrichten_anmeldename_vergeben() } else { t().einrichten_anmeldename_hilfe() })
            />
            <TextField
                label=t().einrichten_passwort()
                value=password
                on_input=typed(password)
                kind="password"
                autocomplete="new-password"
                max=PASSWORD_MAX as u32
                bad=wrong_password
                help=Signal::derive(|| t().einrichten_passwort_hilfe(PASSWORD_MIN as u32))
            />
            <TextField
                label=t().einrichten_passwort_nochmal()
                value=again
                on_input=typed(again)
                kind="password"
                autocomplete="new-password"
                max=PASSWORD_MAX as u32
                on_enter=move |()| go()
                bad=differs
                help=Signal::derive(move || if differs.get() { t().einrichten_verschieden() } else { String::new() })
            />
            {move || {
                let text = match refused.get()? {
                    Refused::Invalid => t().einrichten_angaben(),
                    Refused::TooOften => t().einrichten_zu_oft(),
                    Refused::NoAnswer => t().einrichten_keine_antwort(),
                    // these stand at their field, or in place of the form
                    Refused::WrongKey | Refused::HandleTaken | Refused::AlreadySetUp | Refused::OpenDoor => return None,
                };
                Some(view! { <Banner icon=IconName::Warning text=text kind=BannerKind::Error /> })
            }}
            <Button label=t().einrichten_titel() tone=Tone::Filled size=Size::M block=true busy=busy disabled=empty on_click=move |()| go() />
        }
    };
    // nothing more to fill in: it is set up already, or must not be used
    let over = Memo::new(move |_| refused.get().filter(|r| matches!(r, Refused::AlreadySetUp | Refused::OpenDoor)));
    move || match over.get() {
        Some(Refused::OpenDoor) => view! { <Banner icon=IconName::Warning text=t().einrichten_tuer_offen() kind=BannerKind::Error /> }.into_any(),
        Some(_) => view! {
            <Banner icon=IconName::Info text=t().einrichten_schon_fertig() kind=BannerKind::Quiet />
            <Button label=t().einrichten_weiter() tone=Tone::Filled size=Size::M block=true on_click=move |()| on_done.run(()) />
        }
        .into_any(),
        None => form().into_any(),
    }
}
