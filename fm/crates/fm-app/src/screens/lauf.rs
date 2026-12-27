//! The page of a Lauf (FEATURES.md P6, U12): which Gebiet, since when and how long, how many houses and people, who set how many. Who may
//! run it changes how many are counted and who may join (`beitreten::lauf`), and ends it. What can be done stands in the corner.
//! Every offer is a hint from the rights; what happens is the server's to decide.
use crate::{
    app::{
        actions,
        state::{Place, Ui},
    },
    core::Core,
    model::{bilanz, lauf, overview},
    screens::{
        beitreten::lauf::{Beitreten, LaufLink},
        bilanz::{hold, moment},
        gebiet::act,
    },
    text::t,
    ui::*,
};
use fm_domain::{Action, Body, GebietId, Join, LaufId, LaufStatus};
use fm_protocol::PeopleAsk;
use leptos::prelude::*;

#[derive(Clone, PartialEq)]
struct Seen {
    gebiet: GebietId,
    name: String,
    active: bool,
    when: String,
    houses: u32,
    persons: u16,
    online: usize,
    join: Join,
    who: Vec<(String, u32)>,
    /// Taken back: it has no houses then.
    zurueck: bool,
    /// The marks of the Gebiet are on the device (else who did how much is not known yet).
    held: bool,
    /// Who did how much is for those who may read the marks; an ended Lauf is known to more people than that. Of one taken back there is nothing to say.
    may_read: bool,
    may_run: bool,
    /// Correct it: its name, and once it is over whether it counts.
    may_edit: bool,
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
    /// The Lauf the person is in, as the clock on the map says ([`crate::model::uhr::own`]).
    mine: bool,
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
        let ran = if fm_bilanz::vergessen(l) { t().bilanz_vergessen() } else { bilanz::how_long(&l.time(i.device.server_time(now))) };
        // (the title says its name, if it has one, and else its Gebiet)
        let wo = l.name.is_some().then(|| g.name.clone());
        let when = [wo, Some(bilanz::lauf_when(l.started_at, l.ended_at, moment(now), moment)), Some(ran)];
        let when = when.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let me = i.device.me().principal.clone();
        let sheet = i.device.sheet(&l.blatt);
        let held = sheet.is_some();
        let who = sheet
            .map(|s| lauf::who_did(&s, id))
            .unwrap_or_default()
            .into_iter()
            .map(|(p, n)| {
                let name = if p == me { t().lauf_du() } else { names.iter().find(|(q, _)| *q == p).map_or_else(|| t().lauf_jemand(), |(_, n)| n.clone()) };
                (name, n)
            })
            .collect();
        Some(Seen {
            gebiet: l.blatt.gebiet.clone(),
            name: g.name.clone(),
            active,
            when,
            houses: l.houses,
            persons: l.persons,
            online: i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(id)).count(),
            join: l.join,
            who,
            held,
            may_read: l.zurueck.is_none() && i.device.may_in(Action::Read, &l.blatt, now),
            may_edit: i.device.may_in(Action::ManageGroup, &l.blatt, now),
            may_run: active && i.device.may_in(Action::StartRun, &l.blatt, now),
            zurueck: l.zurueck.is_some(),
            may_count: active && l.is_counted_by(&me) && i.device.may_in(Action::CountPersons, &l.blatt, now),
            may_join: active && i.device.may_join(id, now),
            may_resume: !active
                && i.device.may_in(Action::StartRun, &l.blatt, now)
                && overview::running_in(world, &l.blatt.gebiet).is_none()
                && overview::resumable(world, &l.blatt.gebiet, now).is_some_and(|r| &r.id == id),
            may_link: active && i.device.may_let_in(id, now),
            link_ready: i.device.lets_in_already(id, now),
            mine: crate::model::uhr::own(&i.device).is_some_and(|own| own.id == l.id),
            out_with_it: working.as_ref() == Some(&l.blatt.gebiet) && i.device.lauf() == Some(id),
        })
    })
    .flatten()
}

#[component]
pub fn LaufSheet(core: Core, ui: Ui, lauf: LaufId) -> impl IntoView {
    let id = lauf.clone();
    let info = Memo::new(move |_| seen(core, ui, &id));
    // who did how much is in the marks of the Gebiet: the page holds them while it is open
    let blatt = core.peek(|i| i.device.world().laeufe.get(&lauf).map(|l| l.blatt.clone())).flatten();
    if let Some(blatt) = blatt {
        hold(core, blatt);
    }
    let link = LaufLink::new(core, ui, lauf.clone());
    let ending = RwSignal::new(false);
    let id = StoredValue::new(lauf);
    let is = move |what: fn(&Seen) -> bool| Signal::derive(move || info.with(|s| s.as_ref().is_some_and(what)));
    // (as flags: the buttons stay the ones they are while the numbers above change with every mark)
    let can = Memo::new(move |_| {
        info.with(|s| s.as_ref().map(|s| (s.may_link, s.may_run, s.may_resume, s.out_with_it, s.may_join, s.mine, s.gebiet.clone(), s.name.clone())))
    });
    let acts = move || {
        let Some((may_link, may_run, may_resume, out_with_it, may_join, mine, gebiet, name)) = can.get() else { return Vec::new() };
        let mut acts = Vec::new();
        if may_link {
            let waits = is(|s| !s.link_ready);
            let shared = Act::new(IconName::Send, t().lauf_link_teilen(), move || link.share(name.clone()));
            acts.push(shared.disabled(Signal::derive(move || waits.get() || link.busy.get())));
        }
        if may_run {
            acts.push(Act::new(IconName::Exit, t().lauf_beenden(), move || ending.set(true)).danger());
        }
        if may_resume {
            let on = move || act(core, ui, Body::RunResume { id: id.get_value(), at: None }, &t().lauf_geht_weiter());
            acts.push(Act::new(IconName::Repeat, t().lauf_fortsetzen(), on));
        } else if out_with_it {
            acts.push(Act::new(IconName::Brush, t().lauf_markieren(), move || ui.to_map()));
        } else if may_join {
            let label = if mine { t().marker_weiter_markieren() } else { t().lauf_mitmachen() };
            acts.push(Act::new(IconName::Brush, label, move || actions::go_out(core, ui, &gebiet, Some(id.get_value()))));
        }
        acts
    };
    let count = move |persons: u16| act(core, ui, Body::RunUpdate { id: id.get_value(), persons: Some(persons), join: None, paused: None, at: None }, "");
    let numbers = move || {
        info.get().map(|s| {
            let (gebiet, persons) = (s.gebiet.clone(), s.persons);
            view! {
                <div class="row">
                    {s.active.then(|| view! { <span class="live-dot" aria-hidden="true"></span> })}
                    <p class="body muted grow">{s.when.clone()}</p>
                    {s.may_edit.then(|| view! { <IconButton icon=IconName::Pen label=t().lauf_pflege_titel() on_click=move |()| ui.show(Place::LaufEdit(id.get_value())) /> })}
                    <IconButton icon=IconName::MapPin label=t().lauf_auf_der_karte() on_click=move |()| {
                        ui.to_map();
                        actions::show_gebiet(core, ui, &gebiet);
                    } />
                </div>
                <div class="stats" role="list">
                    {(!s.zurueck).then(|| view! { <div class="stat" role="listitem"><span class="stat-n">{s.houses}</span><span class="stat-l">{t().lauf_haeuser()}</span></div> })}
                    <div class="stat" role="listitem"><span class="stat-n">{persons}</span><span class="stat-l">{t().lauf_personen()}</span></div>
                    {s.active.then(|| view! { <div class="stat" role="listitem"><span class="stat-n">{s.online}</span><span class="stat-l">{t().lauf_online()}</span></div> })}
                </div>
                {s.zurueck.then(|| view! { <ul class="list"><Row headline=t().lauf_pflege_zaehlt_nicht() support=t().lauf_pflege_wie_vorher() lead=Lead::Icon(IconName::Undo) /></ul> })}
                {s.may_count.then(|| view! {
                    <div class="row">
                        <span class="label grow">{t().lauf_gezaehlt()}</span>
                        <IconButton icon=IconName::Minus label=t().lauf_eine_weniger() tone=Tone::Tonal disabled=persons <= 1 on_click=move |()| count(persons - 1) />
                        <span class="title tabular">{persons}</span>
                        <IconButton icon=IconName::Plus label=t().lauf_eine_mehr() tone=Tone::Tonal on_click=move |()| count(persons + 1) />
                    </div>
                })}
            }
        })
    };
    view! {
        <Show
            when=move || info.with(Option::is_some)
            fallback=|| view! { <Empty icon=IconName::Flag title=t().lauf_weg() text=t().lauf_weg_warum() /> }
        >
            <div class="stack lauf-sheet">
                {numbers}
                <Beitreten
                    link=link
                    may_link=is(|s| s.may_link)
                    ready=is(|s| s.link_ready)
                    may_run=is(|s| s.may_run)
                    join=Signal::derive(move || info.with(|s| s.as_ref().map_or(Join::Team, |s| s.join)))
                />
                {move || info.get().filter(|s| s.may_read).map(who_did)}
            </div>
        </Show>
        <Acts acts=Signal::derive(acts) />
        <Dialog open=ending title=t().lauf_beenden_frage() text=t().lauf_beenden_was() on_close=move |()| ending.set(false)>
            <Button label=t().allgemein_abbrechen() tone=Tone::Text on_click=move |()| ending.set(false) />
            <Button label=t().lauf_beenden_ja() tone=Tone::Danger on_click=move |()| {
                ending.set(false);
                act(core, ui, Body::RunEnd { id: id.get_value(), at: None }, &t().lauf_beendet());
            } />
        </Dialog>
    }
}

/// Who set how many.
fn who_did(s: Seen) -> impl IntoView {
    let rows = if !s.held {
        view! { <div class="row"><Loading size=LoadingSize::Small /><span class="body muted">{t().allgemein_laedt()}</span></div> }.into_any()
    } else if s.who.is_empty() {
        // a Lauf from before marks knew theirs has houses and nobody to name
        view! { <p class="body muted">{if s.houses == 0 { t().lauf_noch_nichts() } else { t().lauf_niemand_bekannt() }}</p> }.into_any()
    } else {
        let row = |(who, n): (String, u32)| {
            view! {
                <li class="list-item">
                    <Avatar name=who.clone() />
                    <span class="list-text"><span class="list-headline">{who}</span></span>
                    <span class="list-trail tabular">{t().allgemein_haeuser(n)}</span>
                </li>
            }
        };
        view! { <ul class="list" aria-label=t().lauf_wer_wie_viel()>{s.who.into_iter().map(row).collect_view()}</ul> }.into_any()
    };
    view! {
        <h3 class="list-heading">{t().lauf_wer_wie_viel()}</h3>
        {rows}
    }
}
