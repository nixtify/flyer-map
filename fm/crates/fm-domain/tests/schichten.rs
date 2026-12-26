//! What lies beneath a mark: taking a Lauf back gives every house what was said about it otherwise, whatever the order things arrive in, and a stored
//! or sent part keeps all of it.
use fm_domain::{
    block::{cut, Part},
    Event, Geltung, Key, LaufId, Sheet, Status, MAX_LAYERS,
};
use fm_testkit::{blatt, house, stamp, Rng};
use std::collections::BTreeMap;

const LAEUFE: [&str; 4] = ["l1", "l2", "l3", "l4"];

/// Marks of a few houses in four Läufe and in none, clean-ups, and words about the Läufe.
fn history(rng: &mut Rng, len: u64) -> Vec<Event> {
    let one = |i: u64, rng: &mut Rng| match rng.below(20) {
        0 => Event::MarksRemoved { blatt: blatt("g"), keys: vec![house(rng.below(8))], rev: stamp(10_000 + i, "srv") },
        1..=3 => Event::LaufGilt { blatt: blatt("g"), lauf: LaufId::new(*rng.pick(&LAEUFE)), gilt: rng.chance(40), rev: i },
        _ => Event::MarkSet {
            blatt: blatt("g"),
            key: house(rng.below(8)),
            status: *rng.pick(&Status::ALL),
            op: stamp(10_000 + i, "dev"),
            by: Some((*rng.pick(&["anna", "ben"])).into()),
            lauf: rng.chance(80).then(|| LaufId::new(*rng.pick(&LAEUFE))),
        },
    };
    (1..=len).map(|i| one(i, rng)).collect()
}

fn sheet_of(events: &[Event]) -> Sheet {
    let mut sheet = Sheet::default();
    events.iter().for_each(|e| sheet.apply("srv", e));
    sheet
}

/// The same by the plain reading of the rule: of all edits since the last removal, leaving out the Läufe that are taken back, the newest.
fn plainly(events: &[Event]) -> BTreeMap<Key, Status> {
    let mut out: BTreeMap<Key, Status> = BTreeMap::new();
    let mut back: BTreeMap<&LaufId, bool> = BTreeMap::new();
    for e in events {
        if let Event::LaufGilt { lauf, gilt, .. } = e {
            back.insert(lauf, !gilt);
        }
    }
    for e in events {
        match e {
            Event::MarkSet { key, status, lauf, .. } if !lauf.as_ref().is_some_and(|l| back.get(l) == Some(&true)) => {
                out.insert(key.clone(), *status);
            }
            Event::MarksRemoved { keys, .. } => out.retain(|k, _| !keys.contains(k)),
            _ => {}
        }
    }
    out
}
fn shown(sheet: &Sheet) -> BTreeMap<Key, Status> {
    sheet.live_marks().map(|(k, m)| (k.clone(), m.status)).collect()
}

#[test]
fn every_order_shows_the_newest_mark_whose_lauf_counts() {
    let mut rng = Rng(0xACE);
    let mut hidden = 0;
    for _ in 0..300 {
        let len = 10 + rng.below(80) as u64;
        let events = history(&mut rng, len);
        let whole = sheet_of(&events);
        assert_eq!(shown(&whole), plainly(&events));
        hidden += whole.marks.values().filter(|m| m.removed && !m.darunter.is_empty()).count();
        let mut mixed = events.clone();
        mixed.extend((0..20).map(|_| rng.pick(&events).clone()));
        rng.shuffle(&mut mixed);
        assert_eq!(sheet_of(&mixed), whole, "in any order and however often");
        let (a, b): (Vec<_>, Vec<_>) = events.iter().cloned().partition(|_| rng.chance(50));
        let mut laid = sheet_of(&b);
        laid.merge(sheet_of(&a));
        assert_eq!(laid, whole, "and laid together from two copies");
    }
    assert!(hidden > 50, "some houses had nothing but Läufe that were taken back: {hidden}");
}

#[test]
fn parts_keep_what_lies_beneath_in_whatever_order_they_come() {
    let mut rng = Rng(0xFACE);
    for _ in 0..50 {
        let mut whole = sheet_of(&history(&mut rng, 120));
        whole.hear(&LaufId::new("l4"), Geltung::Weg { bis: 10_120 });
        let mut parts: Vec<Part> = cut(&whole, 4, |_| true).into_values().collect();
        rng.shuffle(&mut parts);
        let mut read = Sheet::default();
        for part in parts {
            let sent = serde_json::to_string(&part).expect("a part");
            assert!(serde_json::from_str::<Part>(&sent).expect("the same part").lay_over(&mut read));
        }
        assert_eq!(read, whole);
        // and as a device keeps it
        assert_eq!(serde_json::from_str::<Sheet>(&serde_json::to_string(&whole).expect("a sheet")).expect("the same sheet"), whole);
    }
}

/// A layer whose Lauf the part does not name is no layer without one: that would cut off what lies beneath.
#[test]
fn a_part_that_points_at_no_lauf_is_refused() {
    let part = |lauf: u32| {
        format!(r#"{{"v":1,"by":["anna"],"m":[["h:w1",1,"000000000200-0000-a",0,0]],"n":[],"d":[[0,2,"000000000100-0000-a",0,0,{lauf}]],"r":["l1"]}}"#)
    };
    let read = |lauf| serde_json::from_str::<Part>(&part(lauf)).expect("a part").lay_over(&mut Sheet::default());
    assert_eq!((read(0), read(1)), (true, false));
}

#[test]
fn a_part_and_a_sheet_of_before_are_still_read() {
    let part = r#"{"v":1,"by":["anna"],"m":[["h:w1",1,"000000000100-0000-a",0,0]],"n":[],"l":{"l1":[0]}}"#;
    let mut sheet = Sheet::default();
    assert!(serde_json::from_str::<Part>(part).expect("a part of before").lay_over(&mut sheet));
    let kept = r#"{"marks":{"h:w1":{"status":"completed","op":"000000000100-0000-a","by":"anna","lauf":"l1"}},"notes":{}}"#;
    assert_eq!(serde_json::from_str::<Sheet>(kept).expect("a sheet of before"), sheet);
}

#[test]
fn what_is_dropped_does_not_come_back() {
    let l2 = LaufId::new("l2");
    let set = |n, wall, lauf: &str| Event::MarkSet {
        blatt: blatt("g"),
        key: house(n),
        status: Status::Completed,
        op: stamp(wall, "dev"),
        by: None,
        lauf: Some(LaufId::new(lauf)),
    };
    let mut sheet = sheet_of(&[set(1, 100, "l1"), set(1, 200, "l2"), set(2, 210, "l2")]);
    let gone = Geltung::Weg { bis: 999 };
    sheet.hear(&l2, gone);
    sheet.apply("dev", &set(4, 300, "l2"));
    assert_eq!(sheet.marks.keys().cloned().collect::<Vec<_>>(), [house(1)], "a late mark of it does not count either");
    assert_eq!(sheet.marks[&house(1)].lauf, Some(LaufId::new("l1")));
    sheet.hear(&l2, Geltung::Stand { rev: 9_999, gilt: true });
    assert_eq!(sheet.geltung[&l2], gone, "for good");
}

/// What cannot be taken back covers everything: a sheet does not grow with what nobody will ever see again.
#[test]
fn nothing_is_kept_beneath_a_mark_of_no_lauf_and_never_more_than_a_few_layers() {
    let set = |wall, lauf: Option<&str>| Event::MarkSet {
        blatt: blatt("g"),
        key: house(1),
        status: Status::Completed,
        op: stamp(wall, "dev"),
        by: None,
        lauf: lauf.map(LaufId::new),
    };
    let many: Vec<Event> = (0..20).map(|n| set(100 + n, Some(&format!("l{n}")))).collect();
    let mut sheet = sheet_of(&many);
    assert_eq!(sheet.layers(), MAX_LAYERS);
    (15..20).for_each(|n| sheet.hear(&LaufId::new(format!("l{n}")), Geltung::Stand { rev: 1, gilt: false }));
    assert_eq!(sheet.layers(), MAX_LAYERS, "that nothing of it counts takes no more room");
    sheet.apply("dev", &set(150, None));
    assert_eq!(sheet.layers(), 1);
    sheet.apply("dev", &set(140, Some("late")));
    assert_eq!(sheet.layers(), 1);
}
