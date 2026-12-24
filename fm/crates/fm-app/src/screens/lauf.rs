//! The page of a Lauf (FEATURES.md P6, U12): which Gebiet, since when and how long, how many houses and people, who set how many. Who may
//! run it changes how many are counted and who may join, hands on a link to join (an invitation as a guest), and ends it.
//! Every offer is a hint from the rights; what happens is the server's to decide.
use crate::{
    app::{
        actions,
        rights::may_manage_people,
        state::{Place, Ui},
    },
    core::Core,
    model::{bilanz, lauf, overview, words},
    screens::{bilanz::moment, gebiet::act},
    text::t,
    ui::*,
};
use fm_domain::{Action, BlattId, Body, GebietId, Join, LaufId, LaufStatus};
use fm_protocol::PeopleAsk;
use fm_rights::{Role, Scope};
use leptos::prelude::*;

#[derive(Clone, PartialEq)]
struct Seen {
    gebiet: GebietId,
    name: String,
    active: bool,
    /// Not an outing but a Sonderänderung: no people, no time, nobody to let in.
    sonder: bool,
    /// A Sonderänderung of this person that is still open, here or on another device.
    mine_open: bool,
    when: String,
    houses: u32,
    persons: u16,
    online: usize,
    join: Join,
    who: Vec<(String, u32)>,
    /// The marks of the Gebiet are on the device (else who did how much is not known yet).
    held: bool,
    /// Who did how much is for those who may read the marks; an ended Lauf is known to more people than that.
    may_read: bool,
    may_run: bool,
    /// How many people are out is theirs to say.
    may_count: bool,
    may_join: bool,
    may_link: bool,
    /// The server knows the Lauf is open by link, so it will make one.
    link_ready: bool,
    /// Ended within a day, nothing else runs in its Gebiet, and the person may start one: it can be gone on with (D1).
    may_resume: bool,
    /// The person marks in it already.
    out_with_it: bool,
}

fn seen(core: Core, ui: Ui, id: &LaufId) -> Option<Seen> {
    core.rev.track();
    let working = ui.working.get();
    let names: Vec<(String, String)> = core.people(PeopleAsk::List).map(|p| p.people.into_iter().map(|x| (x.principal, x.name)).collect()).unwrap_or_default();
    core.read(|i| {
        let world = i.device.world();
        let l = world.laeufe.get(id)?;
        let g = world.gebiet(&l.blatt.gebiet)?;
        let now = crate::core::now();
        let active = l.status == LaufStatus::Active;
        // pauses do not count
        let when = if l.sonder {
            bilanz::lauf_began(l.started_at, moment(now), moment)
        } else {
            let ran = if fm_bilanz::vergessen(l) { t().bilanz_vergessen() } else { bilanz::how_long(&l.time(i.device.server_time(now))) };
            format!("{} · {ran}", bilanz::lauf_when(l.started_at, l.ended_at, moment(now), moment))
        };
        let me = i.device.me().principal.clone();
        let sheet = i.device.sheet(&l.blatt);
        let held = sheet.is_some();
        let who = sheet
            .map(|s| lauf::who_did(&s, id, l.sonder))
            .unwrap_or_default()
            .into_iter()
            .map(|(p, n)| {
                let name = if p == me {
                    "Du".to_string()
                } else {
                    names.iter().find(|(q, _)| *q == p).map_or_else(|| "Jemand aus dem Team".to_string(), |(_, n)| n.clone())
                };
                (name, n)
            })
            .collect();
        Some(Seen {
            gebiet: l.blatt.gebiet.clone(),
            name: g.name.clone(),
            active,
            sonder: l.sonder,
            mine_open: active && l.sonder && l.by == i.device.me().principal,
            when,
            houses: l.houses,
            persons: l.persons,
            online: i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(id)).count(),
            join: l.join,
            who,
            held,
            may_read: i.device.may_in(Action::Read, &l.blatt, now),
            may_run: active && !l.sonder && i.device.may_in(Action::StartRun, &l.blatt, now),
            may_count: active && !l.sonder && l.is_counted_by(&me) && i.device.may_in(Action::CountPersons, &l.blatt, now),
            may_join: active && !l.sonder && i.device.may_join(id, now),
            may_resume: !active
                && !l.sonder
                && i.device.may_in(Action::StartRun, &l.blatt, now)
                && overview::running_in(world, &l.blatt.gebiet).is_none()
                && overview::resumable(world, &l.blatt.gebiet, now).is_some_and(|r| &r.id == id),
            // (the link is shown from the list of invitations, which is for who manages people)
            may_link: may_manage_people(&i.device, now) && i.device.may_let_in(id, now),
            link_ready: i.device.lets_in_already(id, now),
            out_with_it: working.as_ref() == Some(&l.blatt.gebiet) && i.device.lauf() == Some(id),
        })
    })
    .flatten()
}

/// A link to join: an invitation as a guest of this Lauf, handed on by the share sheet (or copied). The guest is in as long as the Lauf is under way.
fn share_link(core: Core, ui: Ui, lauf: &LaufId, name: String) {
    let Some(scope) = core.peek(|i| {
        let frame = i.device.aktion();
        Scope::Lauf { org: frame.org.clone(), aktion: frame.aktion.clone(), lauf: lauf.clone() }
    }) else {
        return;
    };
    let before: Vec<String> = core.people(PeopleAsk::List).map(|p| p.invites.into_iter().map(|i| i.id).collect()).unwrap_or_default();
    match core.people(PeopleAsk::Invite { role: Role::Guest, scope, label: "Link zum Lauf".into() }) {
        // the new invitation is the one that was not there before (the try-out answers at once; a real Aktion a moment later, see `follow`)
        Ok(p) => match p.invites.into_iter().find(|i| !before.contains(&i.id) && !i.code.is_empty()) {
            Some(inv) => {
                let url = crate::platform::join_link(&fm_protocol::display_code(&inv.code));
                crate::platform::share(url, format!("Mitmachen in {name}"), move |how| match how.as_str() {
                    "copied" => ui.note("Link kopiert"),
                    "shared" => {}
                    _ => ui.say("Der Link ließ sich nicht teilen."),
                });
            }
            None => ui.note("Link wird erstellt …"),
        },
        Err(r) => ui.say(format!("Geht nicht: {}", words::reason(&r))),
    }
}

#[component]
pub fn LaufSheet(core: Core, ui: Ui, lauf: LaufId) -> impl IntoView {
    let id = lauf.clone();
    let info = Memo::new(move |_| seen(core, ui, &id));
    // who did how much is in the marks of the Gebiet: the page holds them while it is open (unless the person works there anyway)
    let gebiet = core.peek(|i| i.device.world().laeufe.get(&lauf).map(|l| l.blatt.gebiet.clone())).flatten();
    if let Some(g) = gebiet {
        let mine = StoredValue::new(false);
        let g2 = g.clone();
        // (the person can stop working there while the page is open: from then on it holds them itself)
        Effect::new(move |_| {
            ui.working.track();
            let own = BlattId::own(&g2);
            if core.peek(|i| !i.device.opened().contains(&own) && i.device.may_in(Action::Read, &own, crate::core::now())).unwrap_or(false) {
                core.open(&g2);
                mine.set_value(true);
            }
        });
        on_cleanup(move || {
            if mine.get_value() && ui.working.get_untracked().as_ref() != Some(&g) {
                core.close(&g);
            }
        });
    }
    let ending = RwSignal::new(false);
    let lauf_id = StoredValue::new(lauf.clone());
    let id = lauf.clone();
    view! {
        {move || {
            let Some(s) = info.get() else {
                return view! { <Empty icon=IconName::Flag title="Nicht mehr da" text="Diesen Lauf gibt es nicht mehr, oder du siehst ihn nicht." /> }.into_any();
            };
            let id = id.clone();
            let (g1, g2) = (s.gebiet.clone(), s.gebiet.clone());
            let (i1, i2, i3) = (id.clone(), id.clone(), id.clone());
            let persons = s.persons;
            let name = s.name.clone();
            view! {
                <div class="stack lauf-sheet">
                    <div class="row">
                        {(s.active && !s.sonder).then(|| view! { <span class="live-dot" aria-hidden="true"></span> })}
                        <p class="body muted grow">{if s.sonder { format!("{} · {}", s.name, s.when) } else { s.when.clone() }}</p>
                    </div>
                    <div class="stats" role="list">
                        <div class="stat" role="listitem"><span class="stat-n">{s.houses}</span><span class="stat-l">{t().laeufe_haeuser(s.houses)}</span></div>
                        {(!s.sonder).then(|| view! {
                            <div class="stat" role="listitem"><span class="stat-n">{s.persons}</span><span class="stat-l">"Personen"</span></div>
                            <div class="stat" role="listitem"><span class="stat-n">{s.online}</span><span class="stat-l">"gerade online"</span></div>
                        })}
                    </div>
                    {s.may_read.then(|| view! { <h3 class="list-heading">"Wer hat wie viel"</h3> })}
                    {if !s.may_read {
                        ().into_any()
                    } else if !s.held {
                        view! { <div class="row"><Loading size=LoadingSize::Small /><span class="body muted">"Wird geladen …"</span></div> }.into_any()
                    } else if s.who.is_empty() {
                        // a Lauf from before marks knew theirs has houses and nobody to name
                        let text = if s.houses == 0 { words::LAUF_NOTHING_YET } else { words::LAUF_NOBODY_KNOWN };
                        view! { <p class="body muted">{text}</p> }.into_any()
                    } else {
                        view! {
                            <ul class="list" aria-label="Wer hat wie viel">
                                {s.who.iter().map(|(who, n)| view! {
                                    <li class="list-item">
                                        <Avatar name=who.clone() />
                                        <span class="list-text"><span class="list-headline">{who.clone()}</span></span>
                                        <span class="list-trail tabular">{words::houses(*n)}</span>
                                    </li>
                                }).collect_view()}
                            </ul>
                        }
                        .into_any()
                    }}
                    <Show when=move || s.may_count>
                        <div class="row">
                            <span class="label grow">"Personen gezählt"</span>
                            <IconButton icon=IconName::Minus label="Eine Person weniger" tone=Tone::Tonal disabled=persons <= 1 on_click={
                                let id = i1.clone();
                                move |()| act(core, ui, Body::RunUpdate { id: id.clone(), persons: Some(persons - 1), join: None, paused: None, at: None }, "")
                            } />
                            <span class="title tabular">{persons}</span>
                            <IconButton icon=IconName::Plus label="Eine Person mehr" tone=Tone::Tonal on_click={
                                let id = i2.clone();
                                move |()| act(core, ui, Body::RunUpdate { id: id.clone(), persons: Some(persons + 1), join: None, paused: None, at: None }, "")
                            } />
                        </div>
                    </Show>
                    <Show when=move || s.may_run>
                        <Choice
                            label="Wer darf mitmachen"
                            tonal=true
                            options=vec![(Join::Team, "Die Gruppe", Some(IconName::Users)), (Join::Privat, "Nur mit Einladung", Some(IconName::Lock)), (Join::Alle, "Alle Gruppen", Some(IconName::Flag))]
                            value=Signal::derive(move || s.join)
                            on_change={
                                let id = i3.clone();
                                move |j| act(core, ui, Body::RunUpdate { id: id.clone(), persons: None, join: Some(j), paused: None, at: None }, "")
                            }
                        />
                    </Show>
                    <div class="stack">
                        <Show when=move || s.may_resume>
                            <Button label="Fortsetzen" tone=Tone::Filled size=Size::M block=true icon=IconName::Repeat on_click=move |()| act(core, ui, Body::RunResume { id: lauf_id.get_value(), at: None }, "Lauf geht weiter") />
                        </Show>
                        <Show when=move || s.may_join && !s.out_with_it>
                            <Button label="Mitmachen" tone=Tone::Filled size=Size::M block=true icon=IconName::Tap on_click={
                                let (g, id) = (g1.clone(), id.clone());
                                move |()| actions::go_out(core, ui, &g, Some(id.clone()))
                            } />
                        </Show>
                        <Show when=move || s.mine_open>
                            <Button label=t().laeufe_sonderaenderung_fertig() tone=Tone::Filled size=Size::M block=true icon=IconName::Check on_click=move |()| {
                                if s.out_with_it {
                                    actions::stop_working(core, ui);
                                } else {
                                    act(core, ui, Body::RunEnd { id: lauf_id.get_value(), at: None }, "");
                                }
                            } />
                        </Show>
                        <ButtonGroup>
                            <Button label="Auf der Karte" tone=Tone::Tonal icon=IconName::MapPin on_click={
                                let g = g2.clone();
                                move |()| {
                                    actions::show_gebiet(core, ui, &g);
                                    ui.show(Place::Gebiet(g.clone()));
                                }
                            } />
                            <Show when=move || s.may_link>
                                <Button label="Link teilen" tone=Tone::Tonal icon=IconName::Link busy=!s.link_ready on_click={
                                    let (id, name) = (lauf_id.get_value(), name.clone());
                                    move |()| share_link(core, ui, &id, name.clone())
                                } />
                            </Show>
                            <Show when=move || s.may_run>
                                <Button label="Lauf beenden" tone=Tone::Danger on_click=move |()| ending.set(true) />
                            </Show>
                        </ButtonGroup>
                    </div>
                </div>
            }
            .into_any()
        }}
        // outside the part that is drawn anew with every mark (it would close)
        <Dialog open=ending title="Lauf beenden?" text="Danach zählt nichts mehr zu diesem Lauf. Die Markierungen bleiben." on_close=move |()| ending.set(false)>
            <Button label="Abbrechen" tone=Tone::Text on_click=move |()| ending.set(false) />
            <Button label="Beenden" tone=Tone::Danger on_click=move |()| {
                ending.set(false);
                act(core, ui, Body::RunEnd { id: lauf_id.get_value(), at: None }, "Lauf beendet");
            } />
        </Dialog>
    }
}
