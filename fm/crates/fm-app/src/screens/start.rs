//! The first screen. With a server: sign in, or join with an invitation, then choose the Aktion. Without one (the app opened from files),
//! or to look first: try it out as one of four roles on a made-up Aktion on this device.
use crate::{
    app::{arrive, state::Ui},
    core::{
        abmelden::{self, Left},
        directory::{self, AktionRow, Me},
        setup, Core,
    },
    model::words,
    screens::beitreten::Join,
    ui::*,
};
use fm_local::Persona;
use fm_rights::Role;
use leptos::{prelude::*, task::spawn_local};
use std::{cell::Cell, time::Duration};

fn about(p: Persona) -> (Role, &'static str, IconName) {
    match p {
        Persona::Admin => (Role::Admin, "Gebiete zeichnen, Gruppen und Einladungen verwalten, alles sehen", IconName::Shield),
        Persona::Lead => (Role::Lead, "Die Gruppe Nord führen: Gebiete, Läufe, Leute einladen", IconName::Flag),
        Persona::Member => (Role::Member, "In den Gebieten der Gruppe Nord verteilen und markieren", IconName::Tap),
        Persona::Viewer => (Role::Viewer, "Zusehen, wie weit alles ist, ohne etwas zu ändern", IconName::Eye),
        Persona::Helper => (Role::Helper, "Teile eines Sammelbezirks übernehmen und abholen", IconName::Hand),
    }
}

/// So often signing out is tried again while the server does not confirm it.
const LEAVING_AGAIN: Duration = Duration::from_secs(20);

/// What is known about the server.
#[derive(Clone, PartialEq)]
enum Found {
    Looking,
    /// No server answers here: only the try-out.
    Alone,
    /// Nothing is set up yet, with the secrets still missing.
    New(Vec<String>),
    /// Signed out, and whether it is set up is not known: signing in is offered.
    Unsure,
    SignedOut,
    /// Somebody signed out here, and the server has not confirmed it: until then nobody else can come in.
    Leaving,
    SignedIn(Me, Vec<AktionRow>),
}

thread_local! {
    static ASKED: Cell<u32> = const { Cell::new(0) };
}

/// What is asked from now on counts, and what was asked before no longer does: an old answer may name who has signed out since.
fn ask_anew() -> u32 {
    ASKED.set(ASKED.get().wrapping_add(1));
    ASKED.get()
}

/// Ask the directory who this is and what they may enter. The answer comes after a while; the start screen may be gone by then (the
/// person went into the try-out), so nothing here may count on it: every write after an `await` is a `try_`.
fn look(found: RwSignal<Found>) {
    spawn_local(async move {
        let left = abmelden::go_on().await;
        // (left meanwhile: what the screen after it asks must go on to count)
        if found.is_disposed() {
            return;
        }
        let asked = ask_anew();
        if left == Left::Session {
            found.try_set(Found::Leaving);
            return;
        }
        let now = match directory::me().await {
            Err(()) => Found::Alone,
            Ok(None) => match setup::ask().await {
                Some(s) if s.open => Found::New(s.missing),
                Some(_) => Found::SignedOut,
                None => Found::Unsure,
            },
            Ok(Some(me)) => {
                let list = directory::aktionen().await;
                Found::SignedIn(me, list)
            }
        };
        if asked != ASKED.get() {
            return;
        }
        if let Found::SignedIn(me, _) = &now {
            abmelden::welcome(&me.id);
        }
        // set up, whoever did it and whether or not the answer reached this tab
        if matches!(now, Found::SignedOut | Found::SignedIn(..)) {
            setup::forget();
        }
        found.try_set(now);
    });
}

fn moment() -> impl IntoView {
    view! { <div class="start-card row"><Loading size=LoadingSize::Small /><span class="body muted">"Einen Moment …"</span></div> }
}

#[component]
pub fn Start(core: Core, ui: Ui) -> impl IntoView {
    let found = RwSignal::new(Found::Looking);
    let joined = Callback::new(move |()| look(found));
    look(found);
    // somebody signs out in another tab, or is done with it: this one shows who is signed in, too
    let elsewhere = window_event_listener(leptos::ev::storage, move |e| {
        if abmelden::concerns(e.key().as_deref()) {
            look(found);
        }
    });
    on_cleanup(move || elsewhere.remove());
    // a link with an invitation (`app/arrive.rs`): who is signed in is let in without another question. A code that was refused, and why:
    // it stands in its field then.
    let refused = RwSignal::new(None::<(String, String)>);
    let refusal = move |code: &str| refused.get().filter(|(c, _)| c == code).map(|(_, why)| why);
    Effect::new(move |_| {
        let Some(code) = ui.invited.get().filter(|_| found.with(|f| matches!(f, Found::SignedIn(..)))) else { return };
        if refused.with_untracked(|r| r.as_ref().is_some_and(|(c, _)| *c == code)) {
            return;
        }
        spawn_local(async move {
            match arrive::redeem(core, ui, &code, "").await {
                Ok(true) => {}
                Ok(false) => look(found),
                Err(why) => {
                    refused.try_set(Some((code, why)));
                }
            }
        });
    });
    // the app changed its version while an Aktion was open: back into it, without a tap
    if let Some(open) = crate::app::update::resumed().filter(|_| ui.invited.with_untracked(Option::is_none)) {
        Effect::new(move |_| {
            let back = found.with(|f| match f {
                Found::SignedIn(me, list) => list.iter().find(|a| a.id == open).map(|a| (a.clone(), me.clone())),
                Found::Alone => directory::last().filter(|(a, _)| a.id == open),
                _ => None,
            });
            if let Some((aktion, me)) = back {
                core.join(aktion, me);
            }
        });
    }
    view! {
        <main class="start">
            <section class="start-hero">
                <span class="start-mark" aria-hidden="true"><Icon name=IconName::MapPin /></span>
                <h1 class="display">"Flyer Map"</h1>
                <p class="body-l muted">"Die Karte für das Verteilen von Tür zu Tür: wer wo war, was noch fehlt, und wer gerade unterwegs ist."</p>
            </section>
            {move || match found.get() {
                Found::Looking => moment().into_any(),
                Found::SignedIn(me, list) => match ui.invited.get() {
                    Some(c) => match refusal(&c) {
                        None => moment().into_any(),
                        why => view! { <Join core=core ui=ui code=c refused=why known=true on_joined=joined /> <Aktionen core=core me=me list=list found=found /> }.into_any(),
                    },
                    None => view! { <Aktionen core=core me=me list=list found=found /> <Join core=core ui=ui known=true on_joined=joined /> }.into_any(),
                },
                Found::Leaving => view! { <Leaving found=found /> }.into_any(),
                Found::New(missing) => view! { <super::einrichten::Einrichten missing=missing on_done=move |()| look(found) /> }.into_any(),
                Found::SignedOut | Found::Unsure => match ui.invited.get() {
                    Some(c) => view! { <Join core=core ui=ui code=c on_joined=joined /> <SignIn found=found /> }.into_any(),
                    None => view! { <SignIn found=found /> <Join core=core ui=ui on_joined=joined /> }.into_any(),
                },
                Found::Alone => match directory::last() {
                    // no answer, but this device was in an Aktion: go on there; the edits wait on the device
                    Some((aktion, me)) => {
                        let name = aktion.name.clone();
                        view! {
                            <section class="start-card">
                                <h2 class="title-l">"Ohne Netz"</h2>
                                <p class="body muted">"Der Server ist gerade nicht erreichbar. Du kannst weiterarbeiten; deine Änderungen warten auf dem Gerät und gehen raus, sobald es wieder Netz gibt."</p>
                                <Button label=format!("Weiter in {name}") tone=Tone::Filled icon=IconName::CloudOff on_click=move |()| core.join(aktion.clone(), me.clone()) />
                            </section>
                        }
                        .into_any()
                    }
                    None => view! { <p class="banner quiet">"Diese Ausgabe ist mit keinem Server verbunden. Du kannst die App hier ausprobieren."</p> }.into_any(),
                },
            }}
            <Try core=core />
        </main>
    }
}

#[component]
fn Aktionen(core: Core, me: Me, list: Vec<AktionRow>, found: RwSignal<Found>) -> impl IntoView {
    let empty = list.is_empty();
    let name = me.name.clone();
    // signing out takes what this person kept off the device (it may be shared)
    let person = StoredValue::new(me.id.clone());
    let waiting = RwSignal::new(0usize);
    let meldungen = RwSignal::new(0usize);
    // asking what is unsent takes a moment, and a second tap meanwhile must not sign out twice
    let asking = RwSignal::new(false);
    // the Organisations in which this person may make Aktionen (owner, admin; P3): a new one goes into the first
    let mut orgs: Vec<String> = me.access.grants.iter().map(|g| g.scope.org().0.clone()).collect();
    orgs.sort();
    orgs.dedup();
    orgs.retain(|o| directory::may_manage(&me.access, o, None));
    let org_for_new = StoredValue::new(orgs.first().cloned().unwrap_or_default());
    let (creating, new_name, failed) = (RwSignal::new(false), RwSignal::new(String::new()), RwSignal::new(None::<String>));
    let stay = move || {
        waiting.set(0);
        meldungen.set(0);
    };
    let leave = move || {
        abmelden::begin(&person.get_value());
        // at once: nothing of theirs can be opened any more, however long the server takes
        ask_anew();
        found.set(Found::Looking);
        look(found);
    };
    view! {
        <section class="start-card">
            <div class="row">
                <Avatar name=name.clone() />
                <div class="grow">
                    <h2 class="title-l">{format!("Hallo {name}")}</h2>
                    <p class="body muted">"Wähle die Aktion, in der du heute unterwegs bist."</p>
                </div>
            </div>
            {empty.then(|| view! { <p class="body muted">"Du gehörst noch zu keiner Aktion. Lass dir von der Leitung eine Einladung geben."</p> })}
            <ul class="list">
                {list
                    .into_iter()
                    .map(|row| {
                        let (r, m) = (row.clone(), me.clone());
                        view! {
                            <Row headline=row.name.clone() support="Aktion" lead=Lead::Primary(IconName::Flag) on_click=move |()| core.join(r.clone(), m.clone())>
                                <Icon name=IconName::Chevron />
                            </Row>
                        }
                    })
                    .collect_view()}
            </ul>
            {move || failed.get().map(|e| view! { <Banner icon=IconName::Warning text=e kind=BannerKind::Quiet /> })}
            {(!orgs.is_empty()).then(|| view! {
                <ul class="list" aria-label="Neu">
                    <Row headline="Neue Aktion" lead=Lead::Icon(IconName::Plus) on_click=move |()| {
                        new_name.set(String::new());
                        creating.set(true);
                    } />
                </ul>
            })}
            <Dialog
                open=creating
                title="Neue Aktion"
                on_close=move |()| creating.set(false)
                body=move || view! { <TextField label="Name" value=new_name on_input=move |v| new_name.set(v) max=80u32 /> }
            >
                <Button label="Abbrechen" tone=Tone::Text on_click=move |()| creating.set(false) />
                <Button label="Anlegen" tone=Tone::Filled disabled=Signal::derive(move || new_name.with(|n| n.trim().is_empty())) on_click=move |()| {
                    let (org, name) = (org_for_new.get_value(), new_name.get_untracked().trim().to_string());
                    creating.set(false);
                    spawn_local(async move {
                        match directory::create_aktion(&org, &name).await {
                            Ok(_) => look(found),
                            Err(e) => {
                                failed.set(Some(e));
                            }
                        }
                    });
                } />
            </Dialog>
            <Button
                label="Abmelden"
                tone=Tone::Text
                icon=IconName::Exit
                busy=asking
                on_click=move |()| {
                    asking.set(true);
                    let person = person.get_value();
                    // edits that are not at the server yet would go with what is taken off the device: ask first
                    spawn_local(async move {
                        let edits = crate::core::store::unsent(&person);
                        let reports = crate::core::meldung::unsent(&person).await;
                        // (the screen may be gone by now)
                        if asking.try_set(false).is_some() {
                            return;
                        }
                        if edits + reports > 0 {
                            meldungen.set(reports);
                            waiting.set(edits);
                        } else {
                            leave()
                        }
                    })
                }
            />
            <Dialog
                open=Signal::derive(move || waiting.get() + meldungen.get() > 0)
                title="Noch nicht gesendet"
                text=Signal::derive(move || {
                    let (n, reports) = (waiting.get(), meldungen.get());
                    if n == 0 {
                        return crate::text::t().meldung_beim_abmelden(reports);
                    }
                    if reports > 0 {
                        return crate::text::t().meldung_beides_beim_abmelden(n, reports);
                    }
                    let what = if n == 1 { "Eine Änderung ist".to_string() } else { format!("{n} Änderungen sind") };
                    format!("{what} noch nicht beim Server. Beim Abmelden wird alles von diesem Gerät gelöscht, auch sie. Öffne die Aktion mit Netz, dann gehen sie raus.")
                })
                on_close=move |()| stay()
            >
                <Button label="Abbrechen" tone=Tone::Text on_click=move |()| stay() />
                <Button label="Trotzdem abmelden" tone=Tone::Text on_click=move |()| { stay(); leave() } />
            </Dialog>
        </section>
    }
}

/// Signed out here, but not at the server. It is tried again by itself.
#[component]
fn Leaving(found: RwSignal<Found>) -> impl IntoView {
    let t = crate::text::t();
    // (the answer builds this card anew)
    let busy = RwSignal::new(false);
    let again = window_event_listener(leptos::ev::online, move |_| look(found));
    let timer = set_interval_with_handle(move || look(found), LEAVING_AGAIN);
    on_cleanup(move || {
        again.remove();
        if let Ok(timer) = timer {
            timer.clear();
        }
    });
    view! {
        <section class="start-card">
            <h2 class="title-l">{t.abmelden_offen_titel()}</h2>
            <p class="body muted">{t.abmelden_offen()}</p>
            <Button label=t.abmelden_nochmal() tone=Tone::Filled icon=IconName::Exit busy=busy on_click=move |()| {
                busy.set(true);
                look(found);
            } />
        </section>
    }
}

/// Something of who signed out here is still on the device: said for as long as it is so.
#[component]
fn Traces() -> impl IntoView {
    let stay = RwSignal::new(false);
    spawn_local(async move {
        let still = abmelden::traces_stay().await;
        stay.try_set(still);
    });
    move || stay.get().then(|| view! { <Banner icon=IconName::Warning text=crate::text::t().abmelden_rest() kind=BannerKind::Error /> })
}

#[component]
fn SignIn(found: RwSignal<Found>) -> impl IntoView {
    let (handle, password, error, busy) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(None::<String>), RwSignal::new(false));
    let go = move || {
        busy.set(true);
        spawn_local(async move {
            match directory::sign_in(&handle.get_untracked(), &password.get_untracked()).await {
                Ok(()) => look(found),
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <Traces />
        <section class="start-card">
            <h2 class="title-l">"Anmelden"</h2>
            <TextField label="Name" value=handle on_input=move |v| handle.set(v) icon=IconName::Users autofocus=true />
            <TextField label="Passwort" value=password on_input=move |v| password.set(v) kind="password" on_enter=move |()| go() bad=Signal::derive(move || error.with(Option::is_some)) help=Signal::derive(move || error.get().unwrap_or_default()) />
            <Button label="Anmelden" tone=Tone::Filled busy=busy disabled=Signal::derive(move || handle.with(String::is_empty) || password.with(String::is_empty)) on_click=move |()| go() />
            {crate::core::passkey::available().then(|| view! {
                <Button
                    label="Mit Passkey anmelden"
                    tone=Tone::Tonal
                    icon=IconName::Lock
                    on_click=move |()| {
                        spawn_local(async move {
                            match crate::core::passkey::sign_in().await {
                                Ok(()) => look(found),
                                Err(e) => {
                                    error.try_set(Some(e));
                                }
                            }
                        })
                    }
                />
            })}
        </section>
    }
}

#[component]
fn Try(core: Core) -> impl IntoView {
    view! {
        <section class="start-card">
            <h2 class="title-l">"Ausprobieren"</h2>
            <p class="body muted">"Eine Probe-Aktion mit erfundener Stadt, die nur auf diesem Gerät läuft. Andere sind schon unterwegs."</p>
            <ul class="list">
                {Persona::ALL
                    .into_iter()
                    .map(|p| {
                        let (role, text, icon) = about(p);
                        view! {
                            <Row headline=words::role(role) support=text lead=Lead::Primary(icon) on_click=move |()| core.start(p)>
                                <Icon name=IconName::Chevron />
                            </Row>
                        }
                    })
                    .collect_view()}
            </ul>
        </section>
    }
}
