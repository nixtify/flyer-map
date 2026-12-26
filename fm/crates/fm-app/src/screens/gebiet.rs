//! The sheet of a Gebiet: how far it is, who is out there, and what can be done with it (work in it, start or end a Lauf, take it over,
//! rename or delete it). Every offer is a hint from the rights; what happens is the device's and the server's to decide.
use crate::{
    app::{
        actions,
        state::{Place, Ui},
    },
    core::Core,
    model::{
        overview::{self, Progress},
        words,
    },
    text::t,
    ui::*,
};
use fm_domain::{Action, Art, BlattId, Body, GebietId, Join, LaufId, Sammelstand};
use leptos::prelude::*;

#[derive(Clone, PartialEq)]
struct Seen {
    name: String,
    line: String,
    art: Art,
    rev: u64,
    progress: Progress,
    run: Option<(LaufId, u64, u16, u32, Join)>,
    /// The Lauf under way that the person may be in: marking from here is marking in it.
    joins: Option<LaufId>,
    out_there: usize,
    sammelt: bool,
    stand: Option<Sammelstand>,
    may_read: bool,
    may_mark: bool,
    may_run: bool,
    /// How many people are out is theirs to say.
    may_count: bool,
    may_draw: bool,
    may_collect: bool,
    /// How it got as far as it is, Lauf by Lauf (FEATURES.md W11).
    may_look_back: bool,
    working: bool,
    /// Its map is pinned (else its houses are not known yet).
    mapped: bool,
}

fn seen(core: Core, ui: Ui, g: &GebietId) -> Option<Seen> {
    let houses = core.ground(g).map_or(0, |gr| gr.field.houses.len() as u32);
    let working = ui.working.get().as_ref() == Some(g);
    core.read(|i| {
        let world = i.device.world();
        let gebiet = world.gebiet(g)?;
        let now = crate::core::now();
        let run = overview::running_in(world, g).map(|l| (l.id.clone(), l.started_at, l.persons, l.houses, l.join));
        let out_there = run.as_ref().map_or(0, |(id, ..)| i.device.online().iter().filter(|o| o.lauf.as_ref() == Some(id)).count());
        Some(Seen {
            name: gebiet.name.clone(),
            line: overview::gebiet_line(world, gebiet, houses),
            art: gebiet.art,
            rev: gebiet.rev,
            progress: overview::counted(&i.device, &BlattId::own(g), houses).unwrap_or(Progress { houses, ..Progress::default() }),
            joins: {
                let mine = i.device.lauf().filter(|l| world.laeufe.get(*l).is_some_and(|x| x.blatt == BlattId::own(g)));
                mine.or(run.as_ref().map(|r| &r.0)).filter(|l| i.device.may_join(l, now)).cloned()
            },
            run,
            out_there,
            sammelt: world.sammelt(&i.device.me().principal).is_some_and(|l| l.blatt == BlattId::own(g)),
            stand: world.sammelstand(gebiet),
            may_read: i.device.may(Action::Read, g, now),
            may_mark: i.device.may(Action::Mark, g, now),
            may_run: i.device.may(Action::StartRun, g, now),
            may_count: overview::running_in(world, g)
                .is_some_and(|l| l.is_counted_by(&i.device.me().principal) && i.device.may_in(Action::CountPersons, &l.blatt, now)),
            may_draw: i.device.may(Action::DrawArea, g, now),
            may_collect: i.device.may(Action::Collect, g, now) && world.gebiete.values().all(|h| h.deleted || h.value.parent.as_ref() != Some(g)),
            may_look_back: crate::app::rights::may_see_progress(&i.device, now),
            working,
            mapped: gebiet.map.is_some(),
        })
    })
    .flatten()
}

/// Do it if the rules allow; answers whether it was done.
pub(crate) fn act_ok(core: Core, ui: Ui, body: Body) -> bool {
    match core.check(&body) {
        Ok(()) => {
            core.act(body);
            true
        }
        Err(reason) => {
            ui.say(format!("Geht nicht: {}", words::reason(&reason)));
            false
        }
    }
}

pub(crate) fn act(core: Core, ui: Ui, body: Body, done: &'static str) {
    match core.check(&body) {
        Ok(()) => {
            core.act(body);
            // quietly, and not at all where the sheet shows it already
            if !done.is_empty() {
                ui.note(done);
            }
        }
        Err(reason) => ui.say(format!("Geht nicht: {}", words::reason(&reason))),
    }
}

#[component]
pub fn GebietSheet(core: Core, ui: Ui, gebiet: GebietId) -> impl IntoView {
    let gebiet2 = gebiet.clone();
    let g = gebiet.clone();
    let info = Memo::new(move |_| seen(core, ui, &g));
    let g = gebiet.clone();
    view! {
        {move || {
            let Some(s) = info.get() else {
                return view! { <Empty icon=IconName::MapPin title="Nicht mehr da" text="Dieses Gebiet gibt es nicht mehr, oder du siehst es nicht mehr." /> }.into_any();
            };
            let g = g.clone();
            let (g1, g2, g3, g4, g5) = (g.clone(), g.clone(), g.clone(), g.clone(), g.clone());
            if !s.may_read {
                // an outline of another Gruppe: nothing in it is the person's to see or do
                return view! {
                    <div class="stack">
                        <p class="body muted">{s.line.clone()}</p>
                        <Banner icon=IconName::Lock text="Dieses Gebiet gehört einer anderen Gruppe. Du siehst nur seinen Umriss." kind=BannerKind::Quiet />
                    </div>
                }
                .into_any();
            }
            let meter = if s.progress.percent() >= 100 { Meter::Done } else { Meter::Primary };
            let (mapped, may_draw) = (s.mapped, s.may_draw);
            let prepare = move |()| {
                ui.note("Die Häuser werden ermittelt …");
                core.prepare_map(
                    &g5,
                    move |done: Result<u32, fm_domain::Reason>| match done {
                        Ok(n) => ui.note(format!("Karte bereit · {}", words::houses(n))),
                        Err(r) => ui.say(format!("Geht nicht: {}", words::reason(&r))),
                    },
                )
            };
            view! {
                <div class="stack gebiet-sheet">
                    <p class="body muted">{s.line.clone()}</p>
                    <div class="row">
                        <Progress value=s.progress.percent() label="Fortschritt" meter=meter thick=true />
                        <span class="title tabular">{format!("{} %", s.progress.percent())}</span>
                    </div>
                    <div class="stats four" data-row="" role="list">
                        <div class="stat done" role="listitem"><span class="stat-n">{s.progress.done}</span><span class="stat-l">"erledigt"</span></div>
                        <div class="stat later" role="listitem"><span class="stat-n">{s.progress.later}</span><span class="stat-l">"später"</span></div>
                        <div class="stat nope" role="listitem"><span class="stat-n">{s.progress.nope}</span><span class="stat-l">"geht nicht"</span></div>
                        <div class="stat" role="listitem"><span class="stat-n">{s.progress.open()}</span><span class="stat-l">"offen"</span></div>
                    </div>
                    {s.run.clone().map(|(id, started, persons, houses, _)| {
                        let id2 = id.clone();
                        let offset = -(js_sys::Date::new_0().get_timezone_offset() as i64);
                        view! {
                            <div class="card primary stack">
                                <div class="row">
                                    <span class="live-dot" aria-hidden="true"></span>
                                    <p class="label grow">{format!("Lauf seit {}", overview::clock(started, offset))}</p>
                                </div>
                                <p class="headline">{format!("{} in diesem Lauf", words::houses(houses))}</p>
                                <p class="body">{format!("{persons} Personen gezählt · {} gerade online", s.out_there)}</p>
                                <Button label="Lauf ansehen" tone=Tone::Text icon=IconName::Chart on_click={
                                    let id = id.clone();
                                    move |()| ui.show(Place::Lauf(id.clone()))
                                } />
                                <Show when=move || s.may_run>
                                    <div class="row">
                                        <IconButton icon=IconName::Minus label="Eine Person weniger" tone=Tone::Tonal disabled={persons <= 1 || !s.may_count} on_click={
                                            let id = id.clone();
                                            move |()| act(core, ui, Body::RunUpdate { id: id.clone(), persons: Some(persons - 1), join: None, paused: None, at: None }, "")
                                        } />
                                        <IconButton icon=IconName::Plus label="Eine Person mehr" tone=Tone::Tonal disabled={!s.may_count} on_click={
                                            let id = id.clone();
                                            move |()| act(core, ui, Body::RunUpdate { id: id.clone(), persons: Some(persons + 1), join: None, paused: None, at: None }, "")
                                        } />
                                        <span class="grow"></span>
                                        <Button label="Lauf beenden" tone=Tone::Danger on_click={
                                            let id = id2.clone();
                                            move |()| act(core, ui, Body::RunEnd { id: id.clone(), at: None }, "Lauf beendet")
                                        } />
                                    </div>
                                </Show>
                            </div>
                        }
                    })}
                    {(!mapped).then(|| {
                        let text = if may_draw { "Die Häuser dieses Gebiets sind noch nicht ermittelt." } else { "Die Häuser dieses Gebiets ermittelt das Gerät der Leitung." };
                        view! {
                            <Banner icon=IconName::Download text=text kind=BannerKind::Quiet>
                                {may_draw.then(|| view! { <Button label="Jetzt ermitteln" tone=Tone::Text on_click=prepare /> })}
                            </Banner>
                        }
                    })}
                    <div class="stack">
                        {if s.working {
                            view! { <Button label="Fertig hier" tone=Tone::Tonal size=Size::M block=true icon=IconName::Exit on_click=move |()| { actions::stop_working(core, ui); ui.close(); } /> }.into_any()
                        } else {
                            // what is distributed takes a Lauf: the one there is, or a new one
                            let begins = s.may_mark && s.joins.is_none() && s.may_run && s.art == Art::Austeilen;
                            let label = if begins { "Lauf starten" } else if s.may_mark && (s.joins.is_some() || s.art == Art::Abholen) { "Hier verteilen" } else { "Häuser ansehen" };
                            view! {
                                <Button label=label tone=Tone::Filled size=Size::M block=true icon=if begins { IconName::Flag } else { IconName::Tap } on_click=move |()| {
                                    if begins { ui.show(Place::StartLauf(g1.clone())) } else { actions::go_out(core, ui, &g1, s.joins.clone()) }
                                } />
                            }.into_any()
                        }}
                        <ButtonGroup>
                            <Show when=move || s.may_run && s.run.is_none() && s.art == Art::Austeilen && (s.working || !s.may_mark)>
                                <Button label="Lauf starten" tone=Tone::Tonal icon=IconName::Flag on_click={ let g = g2.clone(); move |()| ui.show(Place::StartLauf(g.clone())) } />
                            </Show>
                            <Show when=move || s.may_collect && s.stand == Some(Sammelstand::Frei) && s.art == Art::Abholen>
                                <Button label="Übernehmen" tone=Tone::Tonal icon=IconName::Hand on_click={ let g = g3.clone(); move |()| act(core, ui, super::abholen::take(&g), "Übernommen") } />
                            </Show>
                            <Show when=move || s.sammelt>
                                <Button label="Zurückgeben" tone=Tone::Tonal icon=IconName::Undo on_click={ let g = g4.clone(); move |()| act(core, ui, Body::Release { gebiet: g.clone(), at: None }, "Zurückgegeben") } />
                            </Show>
                        </ButtonGroup>
                    </div>
                    <ul class="list" aria-label="Mehr">
                        {s.may_look_back.then(|| {
                            let blatt = BlattId::own(&g);
                            view! { <Row headline=t().bilanz_verlauf() lead=Lead::Icon(IconName::Later) on_click=move |()| ui.show(Place::Verlauf(blatt.clone())) /> }
                        })}
                        <Row headline="Hinweise" lead=Lead::Icon(IconName::Message) on_click={
                            let g = g.clone();
                            move |()| ui.show(Place::Notes(g.clone()))
                        } />
                    </ul>
                </div>
            }
            .into_any()
        }}
        <Show when=move || info.with(|i| i.as_ref().is_some_and(|s| s.may_read && s.art == Art::Abholen))>
            <crate::screens::abholen::Abholen core=core ui=ui gebiet=gebiet2.clone() />
        </Show>
        // outside the part that is drawn anew with every mark (its windows would close): shown while the person may draw
        <Show when=move || info.with(|i| i.as_ref().is_some_and(|s| s.may_read && s.may_draw))>
            <crate::screens::gebiet_edit::Manage core=core ui=ui gebiet=gebiet.clone() />
        </Show>
    }
}
