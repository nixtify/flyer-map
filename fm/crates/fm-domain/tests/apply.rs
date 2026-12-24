//! What the events mean: the properties the whole sync rests on (order and repetition do not matter for marks, sheets can be laid over each other,
//! deleted stays deleted) and one scenario per kind of event. Random runs use a fixed seed, so a failure can be repeated.
use fm_domain::{
    apply,
    clock::{encode_clock, ClockState},
    Art, BlattId, Collected, Entry, Event, Gebiet, GebietId, Gruppe, GruppeId, Join, Key, Lauf, LaufId, LaufStatus, Mark, NoteId, Notiz, OpId, Sheet, Status,
    Tally, World,
};
use fm_testkit::{blatt, Rng};
use std::collections::BTreeMap;

fn stamp(wall: u64, node: &str) -> OpId {
    encode_clock(&ClockState { wall, counter: 0, node: node.to_string() })
}
fn gebiet(id: &str) -> GebietId {
    GebietId::new(id)
}
fn house(n: usize) -> Key {
    Key::house(&format!("w{n}"))
}
fn entry(seq: u64, by: &str, event: Event) -> Entry {
    Entry { seq, at: 1_000 + seq, by: by.to_string(), event }
}
fn set(g: &str, key: Key, status: Status, op: OpId) -> Event {
    Event::MarkSet { blatt: blatt(g), key, status, op, by: None, lauf: None }
}

/// Edits and removals of a dozen keys, each with a stamp of its own.
fn history(rng: &mut Rng, len: u64) -> Vec<Entry> {
    (1..=len)
        .map(|i| {
            if i % 7 == 0 {
                let keys = (0..1 + rng.below(3)).map(|_| house(rng.below(12))).collect();
                entry(i, "admin", Event::MarksRemoved { blatt: blatt("g"), keys, rev: stamp(10_000 + i, "srv") })
            } else {
                let status = Status::ALL[rng.below(4)];
                let who = format!("dev{}", rng.below(3));
                entry(i, &who, set("g", house(rng.below(12)), status, stamp(10_000 + i, &who)))
            }
        })
        .collect()
}

fn sheet_of(entries: &[Entry]) -> Sheet {
    let mut sheet = Sheet::default();
    for e in entries {
        sheet.apply(&e.by, &e.event);
    }
    sheet
}

#[test]
fn marks_end_the_same_in_any_order_and_however_often() {
    let mut rng = Rng(0x00C0_FFEE);
    let entries = history(&mut rng, 300);
    let in_order = sheet_of(&entries);
    assert!(in_order.marks.values().any(|m| m.removed) && in_order.live_marks().count() > 0, "the run has both live marks and tombstones");
    for _ in 0..50 {
        let mut mixed = entries.clone();
        for _ in 0..40 {
            mixed.push(entries[rng.below(entries.len())].clone());
        }
        rng.shuffle(&mut mixed);
        assert_eq!(sheet_of(&mixed), in_order);
    }
}

#[test]
fn sheets_laid_over_each_other_give_the_same_sheet_in_any_order() {
    let mut rng = Rng(0x5EED);
    let entries = history(&mut rng, 240);
    let parts: Vec<Sheet> = (0..3).map(|p| sheet_of(&entries.iter().filter(|e| e.seq % 3 == p).cloned().collect::<Vec<_>>())).collect();
    let over = |order: [usize; 3]| {
        let mut sheet = Sheet::default();
        for i in order {
            sheet.merge(parts[i].clone());
        }
        sheet
    };
    let whole = sheet_of(&entries);
    for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2], [1, 2, 0]] {
        assert_eq!(over(order), whole);
    }
    let mut twice = whole.clone();
    twice.merge(whole.clone());
    assert_eq!(twice, whole, "laying a sheet over itself changes nothing");
}

#[test]
fn an_older_edit_never_brings_a_removed_mark_back_and_a_newer_one_does() {
    let mut sheet = Sheet::default();
    sheet.apply("a", &set("g", house(1), Status::Completed, stamp(100, "a")));
    sheet.apply("admin", &Event::MarksRemoved { blatt: blatt("g"), keys: vec![house(1), house(2)], rev: stamp(200, "srv") });
    assert_eq!(sheet.live_marks().count(), 0);
    // from a phone that was offline: made before the clean-up, arriving after it
    sheet.apply("b", &set("g", house(1), Status::Later, stamp(150, "b")));
    sheet.apply("b", &set("g", house(2), Status::Later, stamp(150, "b")));
    assert_eq!(sheet.live_marks().count(), 0, "the tombstone of a key that was never marked holds too");
    sheet.apply("b", &set("g", house(1), Status::Later, stamp(250, "b")));
    assert_eq!(sheet.marks[&house(1)], Mark { status: Status::Later, op: stamp(250, "b"), by: "b".into(), lauf: None, removed: false, darunter: Vec::new() });
}

fn note(id: &str, text: &str, rev: OpId) -> Notiz {
    Notiz { id: NoteId::new(id), key: house(1), blatt: blatt("g"), flag: None, text: text.into(), rev, deleted: false, by: "a".into(), pin: None }
}

#[test]
fn notes_are_won_by_the_newest_stamp_and_removed_ones_stay_as_tombstones() {
    let mut sheet = Sheet::default();
    sheet.apply("a", &Event::NoteSet { note: note("n1", "new", stamp(200, "a")) });
    sheet.apply("a", &Event::NoteSet { note: note("n1", "old", stamp(100, "a")) });
    assert_eq!(sheet.notes[&NoteId::new("n1")].text, "new");
    sheet.apply("a", &Event::NoteSet { note: note("n2", "newer than the clean-up", stamp(400, "a")) });
    sheet
        .apply("admin", &Event::NotesRemoved { blatt: blatt("g"), ids: vec![NoteId::new("n1"), NoteId::new("n2"), NoteId::new("n3")], rev: stamp(300, "srv") });
    let n1 = &sheet.notes[&NoteId::new("n1")];
    assert!(n1.deleted && n1.text.is_empty() && n1.rev == stamp(300, "srv"));
    assert!(!sheet.notes[&NoteId::new("n2")].deleted, "a note edited after the clean-up stays");
    assert!(!sheet.notes.contains_key(&NoteId::new("n3")), "a note that was never held is not made up");
    assert_eq!(sheet.counts().notes, 1);
}

#[test]
fn a_hand_over_leaves_tombstones_in_the_old_gebiet_and_the_marks_keep_their_author() {
    let mut world = World::default();
    let mut sheets: BTreeMap<BlattId, Sheet> = [(blatt("old"), Sheet::default()), (blatt("new"), Sheet::default())].into();
    let made = stamp(100, "anna");
    apply(&mut world, &mut sheets, &entry(1, "anna", set("old", house(1), Status::Completed, made.clone())));
    apply(&mut world, &mut sheets, &entry(2, "anna", Event::NoteSet { note: Notiz { blatt: blatt("old"), ..note("n1", "dog", stamp(110, "anna")) } }));
    // the Move of an admin: the mark arrives in the new Gebiet with its stamp and author, the old Gebiet is told what left
    let arrives = Event::MarkSet { blatt: blatt("new"), key: house(1), status: Status::Completed, op: made.clone(), by: Some("anna".into()), lauf: None };
    apply(&mut world, &mut sheets, &entry(3, "admin", arrives));
    let left = Event::HandedOver { from: blatt("old"), to: blatt("new"), keys: vec![house(1)], notes: vec![NoteId::new("n1")], rev: stamp(500, "srv") };
    apply(&mut world, &mut sheets, &entry(4, "admin", left));
    assert_eq!(
        sheets[&blatt("new")].marks[&house(1)],
        Mark { status: Status::Completed, op: made, by: "anna".into(), lauf: None, removed: false, darunter: Vec::new() }
    );
    assert_eq!(sheets[&blatt("old")].counts(), fm_domain::Counts::default());
    assert!(sheets[&blatt("old")].marks[&house(1)].removed && sheets[&blatt("old")].notes[&NoteId::new("n1")].deleted);
}

fn area(id: &str, rev: u64, name: &str) -> Gebiet {
    Gebiet {
        id: gebiet(id),
        art: Art::Abholen,
        gruppe: None,
        einsammeln: None,
        parent: None,
        name: name.into(),
        ring: vec![[13.0, 51.0], [13.01, 51.0], [13.01, 51.01], [13.0, 51.0]],
        rev,
        collected: None,
        map: None,
    }
}

#[test]
fn the_world_takes_the_later_revision_and_deleted_stays_deleted() {
    let mut world = World::default();
    assert!(world.apply(&Event::GebietSet { gebiet: area("g", 2, "second"), moved: false }));
    world.apply(&Event::GebietSet { gebiet: area("g", 1, "first"), moved: false });
    assert_eq!(world.gebiet(&gebiet("g")).map(|g| g.name.as_str()), Some("second"), "an older revision arriving late changes nothing");
    world.apply(&Event::Collected { gebiet: gebiet("g"), by: "helper".into(), at: 77 });
    assert_eq!(world.gebiet(&gebiet("g")).and_then(|g| g.collected.clone()), Some(Collected { by: "helper".into(), at: 77 }));
    world.apply(&Event::Released { gebiet: gebiet("g") });
    assert_eq!(world.gebiet(&gebiet("g")).and_then(|g| g.collected.clone()), None);
    world.apply(&Event::GebietRemoved { id: gebiet("g"), rev: 3 });
    world.apply(&Event::GebietSet { gebiet: area("g", 4, "back?"), moved: false });
    assert!(world.gebiet(&gebiet("g")).is_none() && world.gebiete[&gebiet("g")].value.rev == 4, "the id of a deleted Gebiet is never alive again");

    let gruppe = Gruppe { id: GruppeId::new("nord"), name: "Nord".into(), color: 3, size: None, schalter: Default::default(), rev: 1 };
    world.apply(&Event::GruppeSet { gruppe: gruppe.clone() });
    world.apply(&Event::GruppeRemoved { id: gruppe.id.clone(), rev: 1 });
    world.apply(&Event::GruppeRemoved { id: GruppeId::new("never-seen"), rev: 9 });
    assert!(world.gruppe(&gruppe.id).is_none() && world.gruppen.len() == 1);

    let lauf = |rev, houses| Lauf {
        id: LaufId::new("l1"),
        blatt: blatt("g"),
        name: None,
        gruppe: None,
        persons: 4,
        join: Join::Team,
        status: LaufStatus::Active,
        started_at: 10,
        ended_at: None,
        uhr: vec![],
        regung: None,
        geschaetzt: 0,
        zurueck: None,
        auch: Default::default(),
        houses,
        by: "lead".into(),
        rev,
    };
    world.apply(&Event::LaufSet { lauf: lauf(2, 30), moved: false });
    world.apply(&Event::LaufSet { lauf: lauf(1, 10), moved: false });
    assert_eq!(world.laeufe[&LaufId::new("l1")].houses, 30);
    world.apply(&Event::LaufRemoved { lauf: lauf(2, 30) });
    world.apply(&Event::LaufSet { lauf: lauf(3, 30), moved: false });
    assert!(world.laeufe.is_empty() && world.laeufe_weg.contains(&LaufId::new("l1")), "a deleted Lauf does not come back");
}

#[test]
fn applying_a_log_twice_is_applying_it_once_and_an_entry_about_a_sheet_not_held_is_skipped() {
    let mut rng = Rng(7);
    let mut entries = history(&mut rng, 60);
    entries.push(entry(61, "admin", Event::GebietSet { gebiet: area("g", 1, "Mitte"), moved: false }));
    entries.push(entry(62, "x", set("elsewhere", house(1), Status::Completed, stamp(20_000, "x"))));
    let run = |times: usize| {
        let mut world = World::default();
        let mut sheets: BTreeMap<BlattId, Sheet> = [(blatt("g"), Sheet::default())].into();
        for _ in 0..times {
            for e in &entries {
                apply(&mut world, &mut sheets, e);
            }
        }
        (world, sheets)
    };
    let (world, sheets) = run(1);
    assert_eq!(run(2), (world.clone(), sheets.clone()));
    assert!(world.gebiet(&gebiet("g")).is_some() && sheets.len() == 1 && !sheets[&blatt("g")].marks.is_empty());
}

#[test]
fn a_sheet_counts_what_is_there() {
    let mut sheet = Sheet::default();
    sheet.apply("a", &set("g", house(1), Status::Completed, stamp(100, "a")));
    sheet.apply("a", &set("g", house(2), Status::Completed, stamp(200, "a")));
    sheet.apply("a", &set("g", house(3), Status::Later, stamp(210, "a")));
    sheet.apply("a", &set("g", Key::segment("s9"), Status::Completed, stamp(220, "a")));
    sheet.apply("a", &set("g", house(4), Status::Completed, stamp(230, "a")));
    sheet.apply("admin", &Event::MarksRemoved { blatt: blatt("g"), keys: vec![house(4)], rev: stamp(300, "srv") });
    assert_eq!(sheet.tally(), Tally { houses: [0, 2, 1, 0], segments: [0, 1, 0, 0] });
    assert_eq!(sheet.counts().marks, 4);
}

#[test]
fn the_names_on_the_wire_are_these() {
    let event = set("g1", house(7), Status::NotDeliverable, stamp(36, "dev"));
    let text = r#"{"seq":5,"at":1005,"by":"anna","event":{"t":"mark-set","gebiet":"g1","key":"h:w7","status":"not-deliverable","op":"00000000010-0000-dev"}}"#;
    assert_eq!(serde_json::to_string(&entry(5, "anna", event.clone())).unwrap(), text);
    assert_eq!(serde_json::from_str::<Entry>(text).unwrap().event, event);
    let mut world = World::default();
    world.apply(&Event::GebietSet { gebiet: area("g", 1, "Mitte"), moved: false });
    world.apply(&Event::GebietRemoved { id: gebiet("g"), rev: 2 });
    assert_eq!(serde_json::from_str::<World>(&serde_json::to_string(&world).unwrap()).unwrap(), world);
}
