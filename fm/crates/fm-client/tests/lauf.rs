//! Being out with a Lauf on a device: the others are told, and what is marked is made in it, with a network or without.
mod rig;

use fm_domain::{Body, LaufId, Status};
use fm_testkit::*;
use rig::{Rig, PACE};

/// "Mitmachen" (FEATURES.md N5): the device says which Lauf the person is out with, and the others see it; after the connection dropped it is
/// said again by itself; once the Lauf has ended nobody is in it.
#[test]
fn the_lauf_one_is_out_with_is_told_and_told_again_after_a_reconnect() {
    let mut rig = Rig::live(anna());
    rig.other(&admin(), run_start("l1", "a1"));
    rig.beat();
    let l1 = fm_domain::LaufId::new("l1");
    let in_it = |rig: &Rig| rig.device.online().iter().any(|o| o.principal == "anna" && o.lauf.as_ref() == Some(&l1));
    let dos = rig.device.join(Some(l1.clone()));
    rig.run(dos);
    rig.beat();
    assert!(in_it(&rig) && rig.device.lauf() == Some(&l1), "the others are told (she hears it too)");
    rig.drop_connection();
    rig.tick(60_000);
    rig.bring();
    rig.beat();
    assert!(rig.device.is_live() && in_it(&rig), "after a reconnect it is said again");
    rig.other(&admin(), Body::RunEnd { id: l1.clone(), at: None });
    rig.beat();
    assert!(!in_it(&rig) && rig.device.lauf().is_none(), "an ended Lauf has nobody in it");
}

/// Starting a Lauf and joining it at once: the device says so before the server knows the Lauf (the start is still on its way), and says it
/// again when the Lauf comes back confirmed.
#[test]
fn joining_a_lauf_just_started_on_this_device_counts_once_the_server_has_it() {
    let mut rig = Rig::live(lead());
    let l1 = fm_domain::LaufId::new("l1");
    let (_, dos) = rig.device.act(run_start("l1", "a1"), rig.now);
    rig.run(dos);
    let dos = rig.device.join(Some(l1.clone()));
    rig.run(dos);
    rig.beat();
    rig.tick(PACE);
    rig.beat();
    rig.beat();
    assert!(rig.device.world().laeufe.contains_key(&l1), "the Lauf is stored");
    assert!(rig.device.online().iter().any(|o| o.principal == "lea" && o.lauf.as_ref() == Some(&l1)), "and she is in it: {:?}", rig.device.online());
}

/// What the server would refuse the device does not show as done.
#[test]
fn nothing_is_marked_in_a_task_at_rest() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    let rahmen = fm_domain::RahmenIn { verteilen: fm_domain::Stand::Abgeschlossen, ..fm_domain::RahmenIn::of(&Default::default()) };
    rig.other(&admin(), Body::Rahmen { rahmen });
    rig.beat();
    assert_eq!(rig.device.mark(&blatt("a1"), &[house(1)], Status::Completed, rig.now), Err(fm_domain::Reason::AufgabeRuht));
}

/// A phone without a network, and the app is closed in between: the Lauf began and paused when the person said so, and the marks are its own.
#[test]
fn a_lauf_begun_offline_keeps_its_times_and_its_marks() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.drop_connection();
    let began = rig.now;
    let l1 = fm_domain::LaufId("l1".into());
    let act = |rig: &mut Rig, body: Body| {
        let (_, dos) = rig.device.act(body, rig.now);
        rig.run(dos);
    };
    act(&mut rig, run_start("l1", "a1"));
    let dos = rig.device.join(Some(l1.clone()));
    rig.run(dos);
    rig.now += 600_000;
    act(&mut rig, Body::RunUpdate { id: l1.clone(), persons: None, join: None, paused: Some(true), at: None });
    rig.now += 600_000;
    rig.restart();
    rig.mark("a1", 1, Status::Completed);
    let marked = rig.now;
    for _ in 0..4 {
        rig.tick(PACE);
        rig.beat();
        rig.bring();
    }
    let lauf = rig.server.world().laeufe[&l1].clone();
    let times: Vec<(u64, bool)> = lauf.changes().iter().map(|c| (c.at, c.paused)).collect();
    assert_eq!(times, [(began, false), (began + 600_000, true)]);
    assert_eq!((lauf.houses, lauf.time(marked).ran), (1, 600_000), "marked after the restart, in the same Lauf");
    assert_eq!(rig.device.sheet(&blatt("a1")).expect("held").marks[&house(1)].lauf, Some(l1));
}

/// Added afterwards: only in the Gebiet of that Lauf, only while it has ended, and only by who may.
#[test]
fn what_is_added_to_an_ended_lauf_counts_for_it() {
    let mut rig = Rig::live(anna());
    let l1 = LaufId::new("l1");
    rig.other(&anna(), run_start("l1", "a1"));
    rig.beat();
    assert_eq!(rig.device.add_to(Some(l1.clone()), rig.now), Err(fm_domain::Reason::RunActive));
    rig.other(&anna(), Body::RunEnd { id: l1.clone(), at: None });
    rig.now += 60_000;
    rig.beat();
    rig.open("a1");
    rig.device.add_to(Some(l1.clone()), rig.now).expect("anna may start one there");
    rig.mark("a1", 1, Status::Completed);
    rig.device.add_to(None, rig.now).expect("no more");
    rig.mark("a1", 2, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    assert_eq!(rig.device.world().laeufe[&l1].houses, 1);
    // gone on with by somebody else: from then on it is not added to, and a mark is one of nobody's Lauf
    rig.device.add_to(Some(l1.clone()), rig.now).expect("ended still");
    rig.other(&anna(), Body::RunResume { id: l1.clone(), at: None });
    rig.beat();
    assert_eq!(rig.device.adding_to(), None);
    // ben works elsewhere
    let mut rig = Rig::live(ben());
    rig.other(&anna(), run_start("l1", "a1"));
    rig.other(&anna(), Body::RunEnd { id: l1.clone(), at: None });
    rig.beat();
    assert!(rig.device.add_to(Some(l1.clone()), rig.now).is_err() && !rig.device.may_add(&l1, rig.now));
}

/// Two phones took the same Gebiet over, one of them without a network. It comes second and is in the Lauf that was there; what its person did
/// counts in it, and the others see them out with it.
#[test]
fn who_took_a_gebiet_over_second_is_out_with_the_first() {
    let mut rig = Rig::live(helper("hugo"));
    rig.open("h1");
    rig.drop_connection();
    let (own, theirs) = (fm_domain::LaufId::new("s1"), fm_domain::LaufId::new("s2"));
    let (_, dos) = rig.device.act(collect("s1", "h1"), rig.now);
    rig.run(dos);
    let dos = rig.device.join(Some(own.clone()));
    rig.run(dos);
    let dos = rig.device.mark(&blatt("h1"), &[house(1)], Status::Completed, rig.now).expect("he is at it, as far as his phone knows");
    rig.run(dos);
    rig.other(&helper("heidi"), collect("s2", "h1"));
    rig.bring();
    for _ in 0..4 {
        rig.tick(PACE);
        rig.beat();
    }
    let world = rig.device.world();
    assert!(!world.laeufe.contains_key(&own) && world.laeufe[&theirs].is_dabei("hugo") && world.laeufe[&theirs].is_dabei("heidi"), "{:?}", world.laeufe);
    assert_eq!((world.laeufe[&theirs].houses, rig.device.lauf()), (1, Some(&theirs)));
    assert!(rig.device.online().iter().any(|o| o.principal == "hugo" && o.lauf.as_ref() == Some(&theirs)), "{:?}", rig.device.online());
}

/// A long day without a network: what was done before leaving, or before it was said to be done, arrives with it, however late.
#[test]
fn leaving_without_a_network_loses_no_house() {
    for (last, hours) in [(release("h1"), 3), (fertig("h1", true), 3), (release("h1"), 30), (fertig("h1", true), 30)] {
        let mut rig = Rig::live(helper("hugo"));
        rig.open("h1");
        let (_, dos) = rig.device.act(collect("s1", "h1"), rig.now);
        rig.run(dos);
        let dos = rig.device.join(Some(fm_domain::LaufId::new("s1")));
        rig.run(dos);
        rig.tick(PACE);
        rig.beat();
        rig.drop_connection();
        let keys: Vec<_> = (0..700).map(house).collect();
        let dos = rig.device.mark(&blatt("h1"), &keys, Status::Completed, rig.now).expect("he is at it");
        rig.run(dos);
        let (_, dos) = rig.device.act(last.clone(), rig.now);
        rig.run(dos);
        assert!(rig.device.outbox().marks.is_empty(), "they stand in line before it, whatever happens until the network is back");
        assert_eq!((rig.status("h1", 1), rig.device.lauf()), (Status::Completed, None), "shown while it waits, and he is out no more");
        rig.now += hours * 60 * 60 * 1000;
        rig.restart();
        for _ in 0..6 {
            rig.tick(PACE);
            rig.bring();
            rig.beat();
        }
        assert_eq!((rig.stored("h1", 1), rig.stored("h1", 699)), (Some(Status::Completed), Some(Status::Completed)), "{last:?} after {hours} hours");
    }
}

/// In a Gebiet of the own Gruppe one may mark without being at it: whoever left is not shown as out there any more.
#[test]
fn whoever_left_is_not_out_there() {
    let mut rig = Rig::live(ben());
    rig.other(&admin(), collected_by(area("a2", fm_domain::Art::Austeilen, Some("sued"), None, square(1, 0), 1), "sued"));
    rig.beat();
    rig.bring();
    rig.other(&admin(), collect("s1", "a2"));
    rig.beat();
    let s1 = fm_domain::LaufId::new("s1");
    let (_, dos) = rig.device.act(collect("s2", "a2"), rig.now);
    rig.run(dos);
    let dos = rig.device.join(Some(s1.clone()));
    rig.run(dos);
    rig.tick(PACE);
    rig.beat();
    let out = |rig: &Rig| rig.device.online().iter().any(|o| o.principal == "ben" && o.lauf.as_ref() == Some(&s1));
    assert!(out(&rig));
    let (_, dos) = rig.device.act(release("a2"), rig.now);
    rig.run(dos);
    rig.tick(PACE);
    rig.beat();
    assert!(!out(&rig) && rig.device.world().laeufe[&s1].status == fm_domain::LaufStatus::Active);
}

/// Whoever leaves a Lauf that is shut to others hears that they left.
#[test]
fn leaving_a_private_lauf_is_heard_of() {
    let mut rig = Rig::live(ben());
    rig.other(&admin(), collected_by(area("a2", fm_domain::Art::Austeilen, Some("sued"), None, square(1, 0), 1), "sued"));
    rig.other(&admin(), collect("s1", "a2"));
    rig.beat();
    rig.bring();
    let act = |rig: &mut Rig, body| {
        let (_, dos) = rig.device.act(body, rig.now);
        rig.run(dos);
        rig.tick(PACE);
        rig.beat();
        rig.bring();
    };
    act(&mut rig, collect("s2", "a2"));
    let shut = fm_domain::Join::Privat;
    rig.other(&admin(), Body::RunUpdate { id: fm_domain::LaufId::new("s1"), persons: None, join: Some(shut), paused: None, at: None });
    rig.beat();
    rig.bring();
    assert!(rig.device.world().sammelt("ben").is_some());
    act(&mut rig, release("a2"));
    assert!(rig.device.outbox().settling.is_empty() && rig.device.world().sammelt("ben").is_none(), "{:?}", rig.device.world().laeufe);
}

/// The notes of a Gebiet come to a device that shows it when its person begins to collect there, and go when they leave. Its marks stay in sight all along.
#[test]
fn notes_come_with_collecting_and_go_with_leaving() {
    let mut rig = Rig::live(helper("hugo"));
    let note = |id: &str| {
        let (id, rev) = (fm_domain::NoteId::new(id), stamp(NOW, id));
        let note = fm_domain::NoteIn { id, key: house(1), blatt: blatt("h1"), flag: None, text: "Hinterhof".into(), rev, deleted: false, pin: None };
        Body::Note { note }
    };
    rig.other(&admin(), note("before"));
    rig.other(&admin(), marks("h1", vec![mark(house(1), Status::Completed, stamp(NOW, "x"))]));
    rig.open("h1");
    let held = |rig: &Rig| rig.device.sheet(&blatt("h1")).map(|s| (s.marks.len(), s.notes.len()));
    assert_eq!(held(&rig), Some((1, 0)));
    let act = |rig: &mut Rig, body| {
        let (_, dos) = rig.device.act(body, rig.now);
        rig.run(dos);
        rig.tick(PACE);
        rig.beat();
    };
    act(&mut rig, collect("s1", "h1"));
    assert!(!rig.wants_snapshot && rig.wants_sheets == [blatt("h1")], "only this sheet is fetched again");
    // what comes before the sheet is there is shown, and is not lost with it
    rig.other(&admin(), note("meanwhile"));
    rig.mark("h1", 2, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    assert_eq!((held(&rig), rig.status("h1", 2)), (Some((2, 1)), Status::Completed));
    rig.bring();
    assert_eq!(held(&rig), Some((2, 2)));
    act(&mut rig, release("h1"));
    assert_eq!(held(&rig), Some((2, 0)), "gone at once");
    assert!(rig.disk.1.as_ref().is_some_and(|b| b.sheets[&blatt("h1")].notes.is_empty()), "from the disk too");
    // asked for while he was at it, and he left before it came: that page is not taken
    act(&mut rig, collect("s2", "h1"));
    assert_eq!(rig.wants_sheets, [blatt("h1")]);
    let page = rig.page(&blatt("h1")).expect("read");
    act(&mut rig, release("h1"));
    let dos = rig.device.got_sheet(page, rig.now);
    rig.run(dos);
    assert_eq!(held(&rig), Some((2, 0)));
    rig.bring();
    assert_eq!(held(&rig), Some((2, 0)));
}

/// Hugo shows `h1`, in which there is one note.
fn before_a_note() -> Rig {
    let mut rig = Rig::live(helper("hugo"));
    let (id, rev) = (fm_domain::NoteId::new("n"), stamp(NOW, "n"));
    let note = fm_domain::NoteIn { id, key: house(1), blatt: blatt("h1"), flag: None, text: "Hinterhof".into(), rev, deleted: false, pin: None };
    rig.other(&admin(), Body::Note { note });
    rig.open("h1");
    assert_eq!(notes_held(&rig), Some(0));
    rig
}

fn notes_held(rig: &Rig) -> Option<usize> {
    rig.device.sheet(&blatt("h1")).map(|s| s.notes.len())
}

/// A sheet fetched with the rights she had comes after the snapshot that was cut by the ones she has now, at the same position: no entry told of it.
#[test]
fn a_sheet_from_before_the_rights_changed_leaves_no_notes_behind() {
    let mut rig = before_a_note();
    rig.who = fm_domain::Caller::new("hugo", admin().access);
    let late = rig.page(&blatt("h1")).expect("read with the old rights");
    assert!(late.notes);
    rig.who = helper("hugo");
    let dos = rig.device.frame(fm_protocol::ServerMsg::Resync { head: 0, floor: 0 }, rig.now);
    rig.run(dos);
    let snapshot = rig.snapshot().expect("a snapshot");
    let dos = rig.device.got_snapshot(snapshot, rig.now);
    rig.run(dos);
    let dos = rig.device.got_sheet(late, rig.now);
    rig.run(dos);
    assert_eq!(notes_held(&rig), Some(0));
}

/// The app is killed after he took the Gebiet over and before its notes came: they come when it runs again.
#[test]
fn the_notes_come_also_when_the_app_was_killed_before_they_did() {
    let mut rig = before_a_note();
    rig.other(&helper("hugo"), collect("s1", "h1"));
    rig.beat();
    assert_eq!(rig.wants_sheets, [blatt("h1")]);
    rig.restart();
    rig.tick(PACE);
    assert!(rig.device.is_live() && !rig.wants_snapshot);
    rig.bring();
    assert_eq!(notes_held(&rig), Some(1));
    // and once they are there they are not asked for again
    rig.restart();
    rig.tick(PACE);
    assert!(rig.device.is_live() && rig.wants_sheets.is_empty());
}

/// His other phone takes the Gebiet over and leaves it, or leaves it and takes it over again, and this one hears of both at once. The sheet it
/// fetched in between was cut by rights he no longer has, or has again.
#[test]
fn a_sheet_from_in_between_does_not_decide_which_notes_are_held() {
    let hugo = helper("hugo");
    for back in [false, true] {
        let mut rig = before_a_note();
        if back {
            rig.other(&hugo, collect("s1", "h1"));
            rig.beat();
            rig.bring();
            assert_eq!(notes_held(&rig), Some(1));
            // (shown anew, so that it is fetched)
            rig.device.close(&blatt("h1"));
        } else {
            rig.device.close(&blatt("h1"));
        }
        rig.conn = None;
        let (first, then) = if back { (release("h1"), collect("s2", "h1")) } else { (collect("s1", "h1"), release("h1")) };
        rig.other(&hugo, first);
        let dos = rig.device.open(&blatt("h1"), rig.now);
        rig.run(dos);
        rig.wants_sheets.clear();
        let page = rig.page(&blatt("h1")).expect("read");
        assert_eq!(page.notes, !back);
        rig.now += 1_000;
        rig.other(&hugo, then);
        rig.beat();
        let dos = rig.device.got_sheet(page, rig.now);
        rig.run(dos);
        rig.device.disconnected(rig.now);
        rig.tick(PACE);
        rig.bring();
        assert!(rig.device.is_live());
        assert_eq!(notes_held(&rig), Some(usize::from(back)), "back: {back}");
    }
}

/// While one sheet is on its way he leaves the Gebiet, somebody writes a note there, and he takes it over again: he was not told of the note, and the sheet is
/// from before.
#[test]
fn a_note_from_while_he_was_away_is_not_missed_by_a_late_sheet() {
    let hugo = helper("hugo");
    let mut rig = before_a_note();
    rig.other(&hugo, collect("s1", "h1"));
    rig.beat();
    assert_eq!(rig.wants_sheets, [blatt("h1")]);
    let page = rig.page(&blatt("h1")).expect("read");
    let (id, rev) = (fm_domain::NoteId::new("away"), stamp(NOW, "away"));
    let note = fm_domain::NoteIn { id, key: house(2), blatt: blatt("h1"), flag: None, text: "Tor zu".into(), rev, deleted: false, pin: None };
    for (who, body) in [(&hugo, release("h1")), (&admin(), Body::Note { note }), (&hugo, collect("s2", "h1"))] {
        rig.now += PACE;
        rig.other(who, body);
        rig.beat();
    }
    rig.wants_sheets.clear();
    let dos = rig.device.got_sheet(page, rig.now);
    rig.run(dos);
    rig.bring();
    assert_eq!(notes_held(&rig), Some(2));
}

/// Ben collects in what is given to his Gruppe, where he may not mark otherwise: his device is told of no other Gebiet by that, and keeps none afterwards.
#[test]
fn collecting_brings_no_other_gebiet_to_the_device() {
    let mut who = ben();
    who.access.grants[0].minus.push(fm_rights::Capability::Mark);
    let mut rig = Rig::live(who.clone());
    rig.other(&admin(), collected_by(area("a2", fm_domain::Art::Austeilen, Some("sued"), None, square(1, 0), 1), "sued"));
    rig.beat();
    rig.bring();
    let known = |rig: &Rig| rig.device.world().gebiete.keys().map(ToString::to_string).collect::<Vec<_>>();
    let before = known(&rig);
    assert!(!before.contains(&"h2".to_string()), "{before:?}");
    rig.other(&who, collect("s1", "a2"));
    rig.beat();
    rig.other(&admin(), area("h2", fm_domain::Art::Abholen, None, Some("h"), inner(0, 2, 1), 1));
    rig.beat();
    rig.bring();
    assert!(rig.device.world().sammelt("ben").is_some());
    assert_eq!(known(&rig), before);
    rig.other(&who, release("a2"));
    rig.beat();
    rig.bring();
    assert_eq!(known(&rig), before);
}

/// The app is updated while he holds a Gebiet as version 9 had it, without a network for days: what he had marked there, and marks until the network is
/// back, arrives. Whether the server had saved that he holds it, or it still stood in the log.
#[test]
fn an_update_loses_no_house_of_a_gebiet_that_is_held() {
    for saved in [true, false] {
        let hugo = helper("hugo");
        let mut rig = Rig::live(hugo.clone());
        rig.open("h1");
        rig.drop_connection();
        let taken = rig.now - 60 * 60 * 1000;
        let holds = |world: &mut serde_json::Value| world["gebiete"]["h1"]["value"]["collected"] = serde_json::json!({"by": "hugo", "at": taken});
        // the server as version 9 left it
        rig.server.rest().expect("saved");
        let mut journal = rig.server.journal_mut().clone();
        let mut record: serde_json::Value = serde_json::from_slice(&journal.blocks[fm_aktion::WORLD]).expect("json");
        if saved {
            holds(&mut record["world"]);
        } else {
            let (no, seq) = (record["beat"].as_u64().expect("beat") + 1, record["head"].as_u64().expect("head") + 1);
            let entry = serde_json::json!({"seq": seq, "at": taken, "by": "hugo", "event": {"t": "collected", "gebiet": "h1", "by": "hugo", "at": taken}});
            let beat = serde_json::json!({"no": no, "entries": [entry]});
            journal.blocks.insert(fm_aktion::log_key(no), serde_json::to_vec(&beat).expect("json"));
        }
        journal.blocks.insert(fm_aktion::WORLD.into(), serde_json::to_vec(&record).expect("json"));
        rig.server = fm_aktion::Aktion::open(journal, rig::frame(), fm_aktion::Config::default()).expect("wakes");
        // and the phone: its copy, and one house that was not sent
        let mut base = serde_json::to_value(rig.disk.1.clone().expect("a copy")).expect("json");
        holds(&mut base["world"]);
        base["form"] = serde_json::json!(3);
        rig.disk.1 = Some(serde_json::from_value(base).expect("read by the new app"));
        let unsent = mark(house(1), Status::Completed, stamp(rig.now, "dev"));
        rig.disk.0.marks.entry(blatt("h1")).or_default().insert(house(1), unsent);
        rig.restart();
        assert!(rig.device.world().sammelt("hugo").is_some(), "he still holds it, before any word of the server");
        rig.mark("h1", 2, Status::Completed);
        rig.now += 3 * 24 * 60 * 60 * 1000;
        rig.tick(0);
        rig.bring();
        rig.tick(PACE);
        rig.beat();
        rig.bring();
        assert_eq!((rig.stored("h1", 1), rig.stored("h1", 2)), (Some(Status::Completed), Some(Status::Completed)), "saved: {saved}");
        assert!(rig.told.is_empty() && rig.device.waiting() == 0, "{:?}", rig.told);
        let count = |world: &fm_domain::World| world.sammelt("hugo").map(|l| l.houses);
        assert_eq!((count(rig.server.world()), count(rig.device.world())), (Some(2), Some(2)));
        // a server that slept before it saved again reads the same
        let mut woken = fm_aktion::Aktion::open(rig.server.journal_mut().clone(), rig::frame(), fm_aktion::Config::default()).expect("wakes");
        assert_eq!(count(woken.world()), Some(2));
        woken.submit(0, &hugo, command("bye", release("h1")), rig.now);
        woken.commit();
        let again = fm_aktion::Aktion::open(woken.into_journal(), rig::frame(), fm_aktion::Config::default()).expect("wakes");
        assert_eq!(count(again.world()), None, "and that he left since");
    }
}

/// Deleted without a network, with the page closed and so its sheet let go: the Lauf stays gone, whatever else is done and even after a restart.
#[test]
fn a_lauf_deleted_offline_does_not_come_back() {
    for gilt in [false, true] {
        let mut rig = Rig::live(lead());
        let l1 = LaufId::new("l1");
        rig.other(&admin(), run_start("l1", "a1"));
        rig.beat();
        rig.other(&admin(), Body::RunEnd { id: l1.clone(), at: None });
        rig.other(&admin(), Body::RunWithdraw { id: l1.clone(), gilt: false });
        rig.beat();
        rig.open("a1");
        rig.drop_connection();
        let ended_at = rig.device.world().laeufe[&l1].ended_at;
        let (_, dos) = rig.device.act(Body::RunRemove { id: l1.clone(), gilt, ended_at }, rig.now);
        rig.run(dos);
        let dos = rig.device.close(&blatt("a1"));
        rig.run(dos);
        let (_, dos) = rig.device.act(run_start("l2", "a1"), rig.now);
        rig.run(dos);
        assert!(!rig.device.world().laeufe.contains_key(&l1), "after another change");
        rig.restart();
        assert!(!rig.device.world().laeufe.contains_key(&l1), "after a restart");
        for ms in [60_000, PACE, PACE] {
            rig.tick(ms);
            rig.bring();
            rig.beat();
        }
        assert_eq!((rig.device.waiting(), rig.device.world().laeufe.get(&l1)), (0, None), "and on the server");
    }
}
