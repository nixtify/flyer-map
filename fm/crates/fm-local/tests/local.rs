//! The try-out Aktion runs the real server; a real device (fm-client) talks to it.
use fm_client::{Config, Device, Do};
use fm_domain::{Action, BlattId, Body, Command, GebietId, Join, Key, LaufId, LaufIn, LaufStatus, Status};
use fm_local::{frame, Local, Persona};
use fm_protocol::{ClientMsg, PeopleAsk, ServerMsg};
use fm_rights::{Grant, Role, Scope};

const NOW: u64 = 1_800_000_000_000;

/// The device and the try-out server, wired as the browser host wires them.
struct Pair {
    local: Local,
    device: Device,
    now: u64,
}

impl Pair {
    fn new(persona: Persona) -> Pair {
        Pair::of(Local::new(persona, NOW))
    }

    fn of(local: Local) -> Pair {
        let device = Device::new(frame(), local.me().clone(), "dev1", Config::default(), None, None, NOW);
        let mut pair = Pair { local, device, now: NOW };
        pair.settle();
        pair
    }

    fn run(&mut self, dos: Vec<Do>) {
        let mut todo = dos;
        while !todo.is_empty() {
            let mut next = Vec::new();
            for what in todo {
                match what {
                    Do::Connect => {
                        next.extend(self.device.connected());
                        for msg in self.local.connect(self.now) {
                            next.extend(self.device.frame(msg, self.now));
                        }
                    }
                    Do::Send(msg) => {
                        for back in self.local.send(msg, self.now) {
                            next.extend(self.device.frame(back, self.now));
                        }
                    }
                    Do::FetchSnapshot => match self.local.snapshot(self.now) {
                        Ok(s) => next.extend(self.device.got_snapshot(s, self.now)),
                        Err(r) => next.extend(self.device.refused(None, &r, self.now)),
                    },
                    Do::FetchSheet(g) => match self.local.sheet(&g, self.now) {
                        Ok(p) => next.extend(self.device.got_sheet(p, self.now)),
                        Err(r) => next.extend(self.device.refused(Some(&g), &r, self.now)),
                    },
                    // (nobody is put out of the try-out)
                    Do::HandIn(_) | Do::SaveOutbox | Do::SaveBase | Do::Tell(_) => {}
                }
            }
            todo = next;
        }
    }

    /// What the server says to a device that does nothing, in so many beats.
    fn messages_in(&mut self, beats: u32) -> usize {
        let pace = u64::from(fm_local::PACE_MS);
        (1..=u64::from(beats)).map(|n| self.local.beat(self.now + n * pace).len()).sum()
    }

    /// Time passes by one beat: the device sends, the server stores and tells.
    fn beat(&mut self) {
        self.now += u64::from(fm_local::PACE_MS);
        let dos = self.device.tick(self.now);
        self.run(dos);
        let msgs = self.local.beat(self.now);
        let dos: Vec<Do> = msgs.into_iter().flat_map(|m| self.device.frame(m, self.now)).collect();
        self.run(dos);
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.beat();
        }
    }
}

#[test]
fn every_persona_starts_live_and_sees_what_its_rights_allow() {
    let seen = |p: Persona| {
        let pair = Pair::new(p);
        assert!(pair.device.is_live(), "{p:?} is live");
        pair.device.world().gebiete.keys().map(|g| g.to_string()).collect::<Vec<_>>()
    };
    let admin = seen(Persona::Admin);
    assert_eq!(admin.len(), 7, "the Admin sees every Gebiet: {admin:?}");
    let member = seen(Persona::Member);
    assert!(member.contains(&"nordstadt".to_string()) && member.contains(&"am-hang".to_string()));
    assert!(!member.contains(&"abholen".to_string()), "a member of a Gruppe does not work in Abholen: {member:?}");
    assert_eq!(seen(Persona::Viewer).len(), 7);
}

#[test]
fn the_others_work_and_the_device_is_told() {
    let mut pair = Pair::new(Persona::Admin);
    let g = BlattId::own(&GebietId::new("nordstadt"));
    let dos = pair.device.open(&g, pair.now);
    pair.run(dos);
    let before = pair.device.tally(&g).houses[Status::Completed.index()];
    assert!(before > 0, "work was done before the app opened");
    for _ in 0..60 {
        pair.beat();
    }
    let after = pair.device.tally(&g).houses[Status::Completed.index()];
    assert!(after > before, "the others went on: {before} -> {after}");
    assert!(pair.device.online().len() >= 3, "the others are online: {:?}", pair.device.online());
    // and what the device holds is what the server holds
    let page = pair.local.sheet(&g, pair.now).unwrap();
    let mut truth = fm_domain::Sheet::default();
    assert!(page.lay_over(&mut truth));
    assert_eq!(pair.device.sheet(&g).unwrap().tally(), truth.tally());
}

#[test]
fn a_mark_of_the_person_is_stored_by_the_server() {
    let mut pair = Pair::new(Persona::Member);
    let g = BlattId::own(&GebietId::new("am-hang"));
    let dos = pair.device.open(&g, pair.now);
    pair.run(dos);
    let field = pair.local.pinned_field(pair.device.world().gebiet(&g.gebiet).unwrap()).expect("its map is pinned");
    let key: Key = field.houses[0].key.clone();
    assert!(pair.device.may_in(Action::Mark, &g, pair.now));
    assert!(pair.device.mark(&g, std::slice::from_ref(&key), Status::NotDeliverable, pair.now).is_err(), "nobody is out there yet");
    let lauf = LaufId::new("l1");
    let run = LaufIn { id: lauf.clone(), blatt: g.clone(), persons: 1, join: Join::Team, sonder: false, at: None };
    let dos = pair.device.act(Body::RunStart { run }, pair.now).1;
    pair.run(dos);
    let dos = pair.device.join(Some(lauf), NOW);
    pair.run(dos);
    let dos = pair.device.mark(&g, std::slice::from_ref(&key), Status::NotDeliverable, pair.now).unwrap();
    pair.run(dos);
    pair.settle();
    assert_eq!(pair.device.waiting(), 0, "nothing left unanswered");
    let page = pair.local.sheet(&g, pair.now).unwrap();
    let mut truth = fm_domain::Sheet::default();
    page.lay_over(&mut truth);
    assert_eq!(truth.marks.get(&key).map(|m| m.status), Some(Status::NotDeliverable));
}

#[test]
fn a_viewer_cannot_mark_and_the_device_knows_it_before_asking() {
    let mut pair = Pair::new(Persona::Viewer);
    let g = BlattId::own(&GebietId::new("nordstadt"));
    assert!(!pair.device.may_in(Action::Mark, &g, pair.now));
    let field = pair.local.pinned_field(pair.device.world().gebiet(&g.gebiet).unwrap()).expect("its map is pinned");
    assert!(pair.device.mark(&g, &[field.houses[0].key.clone()], Status::Completed, pair.now).is_err());
}

#[test]
fn every_gebiet_has_its_map_pinned_and_the_device_sees_the_pins() {
    let pair = Pair::new(Persona::Member);
    for g in pair.device.world().gebiete.values().map(|h| &h.value) {
        let map = g.map.as_ref().unwrap_or_else(|| panic!("{} has no map", g.id));
        let field = pair.local.pinned_field(g).unwrap();
        assert_eq!(map.houses as usize, field.houses.len(), "{}", g.id);
        assert!(field.houses.len() > 20, "{}: {}", g.id, field.houses.len());
        let lost: Vec<_> = field
            .houses
            .iter()
            .filter(|h| h.street.is_none())
            .map(|h| (h.key.to_string(), h.at, h.addr.clone(), fm_domain::map::CellId::of(h.at)))
            .take(3)
            .collect();
        assert!(lost.is_empty(), "{}: {lost:?} {:?}", g.id, map.pins.iter().map(|p| p.cell).collect::<Vec<_>>());
        assert!(field.houses.iter().all(|h| h.key.is_wire_valid()));
    }
}

#[test]
fn a_piece_is_kept_only_when_it_is_one() {
    let mut local = Local::new(Persona::Admin, NOW);
    assert!(local.upload(b"not a piece".to_vec()).is_err());
    let cell = fm_domain::map::CellId::of([13.0, 51.2]);
    let piece = fm_maps::derive(&local.source(cell), cell).unwrap();
    let name = local.upload(piece.bytes()).unwrap();
    assert_eq!(local.piece(&name), Some(&piece.bytes()[..]));
}

/// What happens while the device asks for a sheet reaches it all the same: who is out with a Lauf is told once, not again and again.
#[test]
fn asking_for_a_sheet_swallows_nothing() {
    let mut local = Local::new(Persona::Lead, NOW);
    local.connect(NOW);
    local.send(ClientMsg::Subscribe { since: None }, NOW);
    local.beat(NOW);
    let blatt = BlattId::own(&GebietId::new("nordstadt"));
    let run = LaufIn { id: LaufId::new("l"), blatt: blatt.clone(), persons: 1, join: Join::Team, sonder: false, at: None };
    local.send(ClientMsg::Commands { commands: vec![Command { cid: fm_domain::CommandId::new("c"), body: Body::RunStart { run } }] }, NOW);
    local.beat(NOW);
    local.send(ClientMsg::Presence { lauf: Some(LaufId::new("l")) }, NOW);
    local.sheet(&blatt, NOW).unwrap();
    let out =
        |msgs: Vec<ServerMsg>| msgs.iter().any(|m| matches!(m, ServerMsg::Presence { online } if online.iter().any(|o| o.lauf == Some(LaufId::new("l")))));
    assert!(out(local.beat(NOW + 1000)));
    assert!(!out(local.beat(NOW + 2000)), "and once is enough");
}

#[test]
fn people_are_managed_by_the_rule_of_the_server() {
    let mut lead = Local::new(Persona::Lead, NOW);
    let nord = Scope::Gruppe { org: fm_local::org(), aktion: fm_local::aktion(), gruppe: fm_domain::GruppeId::new("nord") };
    let list = lead.people(PeopleAsk::Invite { role: Role::Member, scope: nord.clone(), label: String::new() }, NOW).unwrap();
    assert_eq!(list.invites.len(), 1);
    assert!(fm_protocol::normalize_code(&list.invites[0].code).is_some());
    // a Lead does not hand out Admin, nor anything in another Gruppe
    assert!(lead
        .people(PeopleAsk::Invite { role: Role::Admin, scope: Scope::Aktion { org: fm_local::org(), aktion: fm_local::aktion() }, label: String::new() }, NOW)
        .is_err());
    let sued = Scope::Gruppe { org: fm_local::org(), aktion: fm_local::aktion(), gruppe: fm_domain::GruppeId::new("sued") };
    assert!(lead.people(PeopleAsk::Invite { role: Role::Member, scope: sued.clone(), label: String::new() }, NOW).is_err());
    // the Lead sees the rights of the Gruppe Nord only
    let anna = list.people.iter().find(|p| p.principal == "p-anna").unwrap();
    assert_eq!(anna.grants.len(), 1);
    let ben = list.people.iter().find(|p| p.principal == "p-ben").unwrap();
    assert!(ben.grants.is_empty(), "rights in another Gruppe are not the Lead's to know");
    // takes Anna's right away; Ben's cannot be taken
    let after = lead.people(PeopleAsk::Revoke { principal: "p-anna".into(), grant: Grant::new(Role::Member, nord) }, NOW).unwrap();
    assert!(after.people.iter().find(|p| p.principal == "p-anna").unwrap().grants.is_empty());
    assert!(lead.people(PeopleAsk::Revoke { principal: "p-ben".into(), grant: Grant::new(Role::Member, sued) }, NOW).is_err());
    // a Member manages nobody
    let mut member = Local::new(Persona::Member, NOW);
    assert!(member.people(PeopleAsk::List, NOW).unwrap().invites.is_empty());
    assert!(member
        .people(PeopleAsk::Invite { role: Role::Viewer, scope: Scope::Aktion { org: fm_local::org(), aktion: fm_local::aktion() }, label: String::new() }, NOW)
        .is_err());
    let _ = ServerMsg::Pace { pace_ms: 1 };
}

/// P5: an open invitation gets a name and holds longer, by who may manage it; nobody else.
#[test]
fn an_invitation_is_named_and_changed_by_who_manages_it() {
    let mut lead = Local::new(Persona::Lead, NOW);
    let nord = Scope::Gruppe { org: fm_local::org(), aktion: fm_local::aktion(), gruppe: fm_domain::GruppeId::new("nord") };
    let made = lead.people(PeopleAsk::Invite { role: Role::Member, scope: nord, label: " Flur ".into() }, NOW).unwrap();
    let id = made.invites[0].id.clone();
    assert_eq!(made.invites[0].label, "Flur");
    let day = 24 * 60 * 60 * 1000;
    let changed = lead.people(PeopleAsk::Change { id: id.clone(), label: " Treppenhaus ".into(), valid_days: Some(28) }, NOW + 5).unwrap();
    assert_eq!((changed.invites[0].label.as_str(), changed.invites[0].not_after), ("Treppenhaus", NOW + 5 + 28 * day));
    let kept = lead.people(PeopleAsk::Change { id: id.clone(), label: "Hof".into(), valid_days: None }, NOW + 9).unwrap();
    assert_eq!(kept.invites[0].not_after, NOW + 5 + 28 * day, "without days it holds as before");
    assert_eq!(lead.people(PeopleAsk::Change { id: "nope".into(), label: "x".into(), valid_days: None }, NOW).err(), Some(fm_domain::Reason::NotFound));
}

/// The city the app is measured on is as large as the plan assumes, and nothing happens in it on its own.
#[test]
fn the_city_is_large_and_still() {
    let mut pair = Pair::of(Local::city(Persona::Admin, NOW));
    let world = pair.device.world();
    let maps: Vec<_> = world.gebiete.values().filter_map(|h| h.value.map.as_ref()).collect();
    assert_eq!((world.gebiete.len(), maps.len()), (100, 100));
    let houses: u32 = maps.iter().map(|m| m.houses).sum();
    assert!((38_000..45_000).contains(&houses), "{houses} houses");
    let done: u32 = (0..100).map(|n| pair.device.tally(&BlattId::own(&GebietId::new(format!("stadt-{n}")))).houses.iter().skip(1).sum::<u32>()).sum();
    assert!((40..50).contains(&(done * 100 / houses)), "{done} of them are done");
    assert!(!pair.device.online().is_empty(), "the device follows the feed");
    assert_eq!(pair.messages_in(20), 0, "nobody works in the city");
    assert!(Pair::new(Persona::Admin).messages_in(20) > 0, "in the town people do");
}

/// There is something to look back on: Läufe that ended days ago, each with the houses done in it (FEATURES.md W11).
#[test]
fn the_past_laeufe_are_there_for_everybody_with_their_houses() {
    for persona in [Persona::Admin, Persona::Member] {
        let pair = Pair::new(persona);
        let world = pair.device.world();
        let of = |id: &str| world.laeufe.get(&fm_domain::LaufId::new(id)).unwrap_or_else(|| panic!("{persona:?} sees {id}"));
        for id in ["nord-1", "nord-2", "nord-3", "sued-1", "sued-2", "hang-1"] {
            let lauf = of(id);
            assert!(lauf.ended_at.is_some_and(|end| pair.now - end > 12 * 60 * 60 * 1000) && lauf.houses > 0, "{id}: {lauf:?}");
        }
        assert_eq!((of("nord-1").time(pair.now).ran, of("nord-3").time(pair.now).geschaetzt), (95 * 60_000, 60 * 60_000));
    }
}

#[test]
fn the_answer_that_comes_while_a_gebiet_opens_is_heard() {
    let mut pair = Pair::new(Persona::Admin);
    let id = LaufId::new("lauf-nordstadt");
    // the end is on its way when the Gebiet is opened, which makes the server store and answer it; then it goes on
    let (_, dos) = pair.device.act(Body::RunEnd { id: id.clone(), at: None }, pair.now);
    pair.run(dos);
    pair.now += u64::from(fm_local::PACE_MS);
    let dos = pair.device.tick(pair.now);
    pair.run(dos);
    assert_eq!(pair.device.waiting(), 1, "the end is sent and not answered");
    let dos = pair.device.open(&BlattId::own(&GebietId::new("nordstadt")), pair.now);
    pair.run(dos);
    let (_, dos) = pair.device.act(Body::RunResume { id: id.clone(), at: None }, pair.now);
    pair.run(dos);
    for _ in 0..3 {
        pair.beat();
        assert_eq!(pair.device.world().laeufe[&id].status, LaufStatus::Active, "it goes on, and stays so");
    }
    assert_eq!(pair.device.waiting(), 0, "both are answered");
}

#[test]
fn what_is_said_while_a_snapshot_is_made_comes_with_the_next_word() {
    let mut pair = Pair::new(Persona::Admin);
    let end = Body::RunEnd { id: LaufId::new("lauf-nordstadt"), at: None };
    let (_, dos) = pair.device.act(end, pair.now);
    pair.run(dos);
    pair.now += u64::from(fm_local::PACE_MS);
    let dos = pair.device.tick(pair.now);
    pair.run(dos);
    pair.local.snapshot(pair.now).expect("the Admin may have it");
    let said = pair.local.beat(pair.now);
    assert!(said.iter().any(|m| matches!(m, ServerMsg::Answers { answers, .. } if answers.len() == 1)), "the answer to the end: {said:?}");
}
