//! What is read is cut to who reads: the world, a sheet, the entries missed. And the keeping adds nothing to the rules and loses nothing: random
//! beats against the server and against the bare rules end in the same state, through waking and through failed writes.
use fm_aktion::{Aktion, Config, Fault, MemJournal, Read};
use fm_domain::{
    clock::ClockState, handle, judge::SERVER, Art, Aufgabe, BlattId, Body, Caller, Event, FertigIn, Frame, Join, Key, Limits, Reason, Sheet, Status, World,
};
use fm_protocol::{Catchup, SheetPage};
use fm_testkit::*;
use std::collections::BTreeMap;

fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

fn furnished(config: Config) -> Aktion<MemJournal> {
    furnished_with(config, furniture())
}
/// Nobody is or was out yet.
fn quiet() -> Aktion<MemJournal> {
    furnished_with(Config::default(), furniture().into_iter().filter(|b| !matches!(b, Body::RunStart { .. })).collect())
}
fn furnished_with(config: Config, bodies: Vec<Body>) -> Aktion<MemJournal> {
    let mut aktion = Aktion::open(MemJournal::default(), frame(), config).expect("open");
    for (i, body) in bodies.into_iter().enumerate() {
        aktion.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
    }
    assert!(aktion.commit().answers.iter().all(|(_, a)| a.verdict.is_accepted()));
    aktion
}

fn beat(aktion: &mut Aktion<MemJournal>, cid: &str, who: &Caller, body: Body) -> fm_aktion::Committed {
    aktion.submit(0, who, command(cid, body), NOW);
    aktion.commit()
}

fn one(g: &str, n: usize, wall: u64) -> Body {
    marks(g, vec![mark(house(n), Status::Completed, stamp(wall, "x"))])
}

#[test]
fn the_snapshot_shows_each_caller_the_world_it_may_see() {
    let mut a = furnished(Config::default());
    beat(&mut a, "m1", &anna(), one("a1", 1, NOW));
    beat(&mut a, "m2", &ben(), one("a2", 1, NOW));
    beat(&mut a, "l1", &lead(), run_start("l1", "a1"));
    beat(&mut a, "g", &admin(), area("a3", Art::Austeilen, None, None, square(2, 0), 0));
    beat(&mut a, "gx", &admin(), Body::GebietRemove { id: gebiet("a3"), base_rev: 1 });
    let seen = |a: &mut Aktion<MemJournal>, who: &Caller| {
        let s = a.snapshot(who, NOW).expect("snapshot");
        let ids = |keys: Vec<String>| keys.join(" ");
        (
            ids(s.world.gebiete.keys().map(|g| g.to_string()).collect()),
            ids(s.tallies.keys().map(|b| b.to_string()).collect()),
            s.world.gruppen.len(),
            s.world.laeufe.len(),
        )
    };
    assert_eq!(seen(&mut a, &admin()), ("a1 a2 h h1 h2".into(), "a1 a1!e a2 a2!e h h1 h2".into(), 2, 3), "nothing deleted");
    assert_eq!(seen(&mut a, &anna()), ("a1 a2".into(), "a1 a1!e a2 a2!e".into(), 2, 2), "the outlines of her world and how far it is");
    assert_eq!(seen(&mut a, &ben()), ("a1 a2".into(), "a1 a1!e a2 a2!e".into(), 2, 1), "a Lauf under way is of those who may read its Gebiet");
    assert_eq!(
        seen(&mut a, &helper("hugo")),
        ("a1 a2 h h1 h2".into(), "a1 a1!e a2 a2!e h h1 h2".into(), 2, 0),
        "a Helper may collect everywhere, and learns of the distributing only how far it is"
    );
    assert_eq!(seen(&mut a, &guest("gast", &["l1"])), ("a1".into(), "a1".into(), 0, 2), "a guest of the Lauf: that Gebiet in that task and who is out there");
    assert!(matches!(a.snapshot(&stranger(), NOW), Err(Reason::Forbidden { .. })));
    let snapshot = a.snapshot(&anna(), NOW).expect("snapshot");
    assert_eq!((snapshot.head, snapshot.tallies[&blatt("a1")].houses), (a.head(), [0, 1, 0, 0]));
    assert!(snapshot.world.gebiete.values().all(|h| !h.deleted));
}

/// That a Gebiet is done is part of how far it is: whoever is told the one is told the other, in a snapshot as by an event.
#[test]
fn whoever_knows_how_far_a_gebiet_is_knows_that_it_is_done() {
    let mut a = furnished(Config::default());
    beat(&mut a, "l1", &lead(), run_start("l1", "a1"));
    // of another Gruppe; and in the very Gebiet of the guest's Lauf, but in the task that is not theirs
    let collected = a.world().gebiet(&gebiet("a1")).and_then(|g| g.blatt(Aufgabe::Einsammeln)).expect("they are collected in too");
    for (cid, blatt) in [("other", blatt("a2")), ("task", collected)] {
        beat(&mut a, cid, &admin(), Body::Fertig(FertigIn { blatt: blatt.clone(), fertig: true, at: None, geschaetzt: 0 }));
        let event = Event::FertigSet { blatt: blatt.clone(), fertig: Some(a.world().fertig[&blatt].clone()) };
        for (who, knows) in [(admin(), true), (anna(), true), (ben(), true), (helper("hugo"), true), (guest("gast", &["l1"]), false)] {
            let snapshot = a.snapshot(&who, NOW).expect("snapshot");
            assert_eq!((snapshot.world.fertig.contains_key(&blatt), a.ctx(&who, NOW).sees(a.world(), &event)), (knows, knows), "{blatt} {who:?}");
        }
    }
}

/// What was done stays part of how far the Aktion is, however long ago it was (FEATURES.md W11).
#[test]
fn a_lauf_that_ended_long_ago_is_still_in_the_snapshot() {
    let mut a = quiet();
    beat(&mut a, "l1", &lead(), run_start("l1", "a1"));
    beat(&mut a, "e1", &lead(), Body::RunEnd { id: fm_domain::LaufId::new("l1"), at: None });
    let half_a_year = NOW + 180 * 24 * 60 * 60 * 1000;
    for who in [admin(), anna(), ben()] {
        let laeufe = a.snapshot(&who, half_a_year).expect("snapshot").world.laeufe;
        assert_eq!(laeufe.keys().map(|l| l.as_str()).collect::<Vec<_>>(), ["l1"], "{}", who.principal);
    }
}

/// Everybody is told of a Lauf that ended and of a Gebiet that is done, but who collected there only those who read its sheet, and each their own
/// part. In a snapshot as by an entry, and nowhere in what goes out.
#[test]
fn who_collected_is_for_those_who_work_there() {
    let mut a = furnished(Config::default());
    beat(&mut a, "give", &admin(), collected_by(area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), 1), "nord"));
    let before = a.head();
    beat(&mut a, "c1", &anna(), collect("s1", "a1"));
    beat(&mut a, "c2", &lead(), collect("s1", "a1"));
    let id = fm_domain::LaufId::new("s1");
    let blatt = a.world().laeufe[&id].blatt.clone();
    beat(&mut a, "done", &anna(), Body::Fertig(FertigIn { blatt, fertig: true, at: None, geschaetzt: 0 }));
    assert_eq!(a.world().laeufe[&id].status, fm_domain::LaufStatus::Ended);
    // whose names are in what the caller gets, once in the snapshot and once in the entries
    let told = |a: &mut Aktion<MemJournal>, who: &Caller| {
        let world = serde_json::to_string(&a.snapshot(who, NOW).expect("snapshot").world).expect("json");
        let Ok(Catchup::Entries { entries, .. }) = a.catchup(who, before, 100, NOW) else { panic!("{who:?} starts over") };
        assert!(entries.iter().any(|e| matches!(e.event, Event::LaufEnded { .. })) && entries.iter().any(|e| matches!(e.event, Event::FertigSet { .. })));
        let entries = serde_json::to_string(&entries).expect("json");
        [world, entries].map(|text| [anna(), lead()].map(|p| text.contains(&format!("\"{}\"", p.principal))))
    };
    for who in [anna(), lead(), admin(), viewer()] {
        assert_eq!(told(&mut a, &who), [[true; 2]; 2], "{who:?}");
    }
    assert_eq!(told(&mut a, &ben()), [[false; 2]; 2]);
    // now it is collected by the others: they read who was there, and Anna knows no more than her part
    beat(&mut a, "pass", &admin(), collected_by(area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 2), "sued"));
    let along = |a: &mut Aktion<MemJournal>, who: &Caller| {
        let lauf = a.snapshot(who, NOW).expect("snapshot").world.laeufe[&id].clone();
        (lauf.by, lauf.mit.into_iter().map(|m| m.wer).collect::<Vec<_>>())
    };
    let (anna, lead) = (anna(), lead());
    assert_eq!(along(&mut a, &ben()), (anna.principal.clone(), vec![anna.principal.clone(), lead.principal.clone()]));
    assert_eq!(along(&mut a, &anna), (anna.principal.clone(), vec![anna.principal.clone()]));
    assert_eq!(along(&mut a, &lead), (String::new(), vec![lead.principal.clone()]));
}

/// Who comes later counts the same Läufe under the same names as who was there: the Gebiet and the Gruppe of a Lauf come along when they are gone.
#[test]
fn what_a_lauf_names_stays_in_the_snapshot_when_it_is_deleted() {
    let mut a = quiet();
    let id = fm_domain::LaufId::new("l1");
    beat(&mut a, "l1", &lead(), run_start("l1", "a1"));
    beat(&mut a, "e1", &lead(), Body::RunEnd { id: id.clone(), at: None });
    beat(&mut a, "give", &admin(), area("a1", Art::Austeilen, None, None, square(0, 0), 1));
    beat(&mut a, "gx", &admin(), Body::GebietRemove { id: gebiet("a1"), base_rev: 2 });
    beat(&mut a, "rx", &admin(), Body::GruppeRemove { id: fm_domain::GruppeId::new("nord"), base_rev: 1 });
    for who in [admin(), ben()] {
        let s = a.snapshot(&who, NOW).expect("snapshot");
        let (lauf, name) = (&s.world.laeufe[&id], who.principal.clone());
        let (g, gruppe) = (&s.world.gebiete[&gebiet("a1")], &s.world.gruppen[lauf.gruppe.as_ref().expect("a Gruppe")]);
        assert!(g.deleted && gruppe.deleted, "{name}: they come as what they are");
        assert_eq!((g, gruppe), (&a.world().gebiete[&gebiet("a1")], &a.world().gruppen[&gruppe.value.id]), "{name}");
        assert!(!s.tallies.contains_key(&blatt("a1")), "{name}: nobody asks how far it is any more");
    }
}

#[test]
fn a_deleted_gruppe_is_known_before_the_lauf_that_names_it_is_seen() {
    let mut a = quiet();
    beat(&mut a, "l1", &lead(), run_start("l1", "a1"));
    beat(&mut a, "give", &admin(), area("a1", Art::Austeilen, None, None, square(0, 0), 1));
    beat(&mut a, "rx", &admin(), Body::GruppeRemove { id: fm_domain::GruppeId::new("nord"), base_rev: 1 });
    let s = a.snapshot(&ben(), NOW).expect("snapshot");
    assert!(s.world.laeufe.is_empty(), "under way, and not his to see");
    assert!(s.world.gruppen.get(&fm_domain::GruppeId::new("nord")).is_some_and(|h| h.deleted), "when it ends he is told of the Lauf, not of the Gruppe");
}

#[test]
fn a_sheet_goes_out_as_it_is_stored_plus_what_came_after() {
    let mut a = furnished(Config::default());
    beat(&mut a, "m1", &anna(), one("a1", 1, NOW));
    let read = |a: &mut Aktion<MemJournal>| a.sheet(&anna(), &blatt("a1"), NOW).expect("sheet");
    let fresh = read(&mut a);
    assert_eq!((fresh.parts.len(), fresh.tail.len()), (0, 1), "nothing saved yet: the one entry");
    a.rest().expect("rest");
    beat(&mut a, "m2", &anna(), one("a1", 2, NOW));
    beat(&mut a, "m3", &ben(), one("a2", 9, NOW));
    beat(&mut a, "w", &lead(), area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), 1));
    let page = read(&mut a);
    assert_eq!((page.parts.len(), page.tail.len(), page.head), (1, 1, a.head()), "the saved part and the mark after it; nothing of other Gebiete or the world");
    let typed: SheetPage = serde_json::from_slice(&page.to_json()).expect("the bytes are the JSON of a page");
    assert_eq!(Some(&typed), page.page().as_ref());
    let mut sheet = Sheet::default();
    assert!(typed.lay_over(&mut sheet));
    assert_eq!(sheet.live_marks().map(|(k, _)| k.to_string()).collect::<Vec<_>>(), ["h:w1", "h:w2"]);
    assert!(matches!(a.sheet(&anna(), &blatt("a2"), NOW), Err(Reason::Forbidden { .. })), "the outline is not the marks");
    assert_eq!(a.sheet(&anna(), &blatt("h1"), NOW), Err(Reason::NotFound));
    a.submit(0, &anna(), command("open", one("a1", 3, NOW)), NOW);
    let (stored, rows) = (a.head(), a.journal_mut().rows_written);
    assert_eq!((read(&mut a), stored), (page, 15), "what is stored, and nothing of the open beat");
    assert!(!a.store_first(fm_aktion::Read::Stored) && a.journal_mut().rows_written == rows && a.has_open(), "it costs no row, and the beat goes on");
    assert_eq!(a.snapshot(&anna(), NOW), Err(Reason::Storage), "the world holds the open beat: that is stored first");
}

/// Whoever collects along reads the notes there. That somebody came, left or was done is stored before a sheet or the log is read: a beat that is lost
/// must not have decided who was told of a note.
#[test]
fn nobody_reads_notes_by_what_is_not_stored() {
    let mut a = furnished(Config::default());
    let (hugo, heidi) = (helper("hugo"), helper("heidi"));
    beat(&mut a, "c1", &hugo, collect("l1", "h1"));
    // (hugo stays: the Lauf goes on whether she is there or not)
    for (cid, body) in [("c2", collect("l2", "h1")), ("r", release("h1"))] {
        a.submit(0, &heidi, command(cid, body), NOW);
        assert!(a.store_first(Read::Stored), "{cid}");
        assert_eq!(a.sheet(&heidi, &blatt("h1"), NOW).err(), Some(Reason::Storage), "{cid}");
        assert!(a.commit().answers[0].1.verdict.is_accepted(), "{cid}");
        assert_eq!(a.sheet(&heidi, &blatt("h1"), NOW).map(|bytes| bytes.notes), Ok(cid == "c2"), "{cid}");
    }
}

/// Who may not read the notes gets the sheet without them, whether they are stored, or came since. The others get the very bytes.
#[test]
fn a_sheet_goes_out_without_the_notes_to_those_who_may_not_read_them() {
    let write = |n: usize, text: &str| Body::Note {
        note: fm_domain::NoteIn {
            id: fm_domain::NoteId::new(format!("n{n}")),
            key: house(n),
            blatt: blatt("h1"),
            flag: None,
            // (what looks like an empty list of notes is still a text)
            text: format!("{text} \"n\":[]"),
            rev: stamp(NOW, "admin"),
            deleted: false,
            pin: None,
        },
    };
    let mut a = furnished(Config::default());
    beat(&mut a, "n1", &admin(), write(1, "stored"));
    beat(&mut a, "m1", &admin(), one("h1", 1, NOW));
    a.rest().expect("saved");
    beat(&mut a, "n2", &admin(), write(2, "since"));
    beat(&mut a, "m2", &admin(), one("h1", 2, NOW));
    let hugo = helper("hugo");
    let read = |a: &mut Aktion<MemJournal>, who: &Caller| {
        let bytes = a.sheet(who, &blatt("h1"), NOW).expect("sheet");
        let mut sheet = Sheet::default();
        assert!(bytes.page().expect("readable").lay_over(&mut sheet));
        (String::from_utf8(bytes.to_json()).expect("text"), sheet.marks.len(), sheet.notes.len())
    };
    let (text, marks, notes) = read(&mut a, &hugo);
    assert!(!text.contains("stored") && !text.contains("since"), "{text}");
    assert_eq!((marks, notes), (2, 0));
    beat(&mut a, "c", &hugo, collect("s1", "h1"));
    let (_, marks, notes) = read(&mut a, &hugo);
    assert_eq!((marks, notes), (2, 2), "he collects there now");
}

#[test]
fn catching_up_shows_what_the_caller_may_see_and_says_when_it_is_too_late() {
    let mut a = furnished(Config { ring: 6, save_every: 2, ..Config::default() });
    let kinds = |c: &Catchup| match c {
        Catchup::Entries { entries, .. } => entries.iter().map(|e| e.event.kind()).collect::<Vec<_>>().join(" "),
        Catchup::Resync { .. } => "resync".into(),
    };
    let all = a.catchup(&anna(), 0, 100, NOW).expect("catch up");
    assert_eq!(kinds(&all), "gruppe-set gruppe-set gebiet-set gebiet-set lauf-set", "the Gruppen and the outlines of her world; nothing of Abholen");
    assert!(matches!(all, Catchup::Entries { next: 9, head: 9, more: false, .. }), "her position is the head, past what she may not see");
    let Catchup::Entries { entries, next, more, .. } = a.catchup(&anna(), 0, 3, NOW).expect("page") else { panic!("entries") };
    assert_eq!((entries.len(), next, more), (3, 3, true));
    assert_eq!(kinds(&a.catchup(&anna(), next, 3, NOW).expect("page")), "gebiet-set lauf-set");
    beat(&mut a, "m1", &anna(), one("a1", 1, NOW));
    beat(&mut a, "m2", &ben(), one("a2", 1, NOW));
    beat(&mut a, "m3", &anna(), one("a1", 2, NOW));
    assert_eq!(
        kinds(&a.catchup(&anna(), 9, 100, NOW).expect("catch up")),
        "mark-set lauf-set mark-set lauf-set",
        "read back from the log: two of three are hers to see"
    );
    assert_eq!(kinds(&a.catchup(&ben(), 13, 100, NOW).expect("catch up")), "");
    assert_eq!(kinds(&a.catchup(&anna(), 16, 100, NOW).expect("ahead")), "resync", "ahead of everything that ever was");
    assert!(matches!(a.catchup(&stranger(), 0, 100, NOW), Err(Reason::Forbidden { .. })));
    for n in 0..8 {
        beat(&mut a, &format!("x{n}"), &anna(), one("a1", 10 + n, NOW));
    }
    assert!(a.floor() >= 9, "the ring of six beats has overwritten the start: floor {}", a.floor());
    assert_eq!(kinds(&a.catchup(&anna(), a.floor() - 1, 100, NOW).expect("behind")), "resync");
    assert_eq!(kinds(&a.catchup(&anna(), a.floor(), 100, NOW).expect("just kept")).split(' ').count() as u64, a.head() - a.floor());
    let mut woken = Aktion::open(a.journal_mut().clone(), frame(), Config { ring: 6, save_every: 2, ..Config::default() }).expect("wake");
    assert_eq!(woken.catchup(&anna(), a.floor(), 100, NOW), a.catchup(&anna(), a.floor(), 100, NOW), "a woken server keeps the same log");
}

/// A Lauf open to all showed her the Gebiet. Its end takes that from her, so nobody tells her that the Gebiet was deleted after it.
#[test]
fn whoever_missed_the_end_of_a_lauf_and_that_its_gebiet_was_deleted_starts_over() {
    let mut a = quiet();
    let id = fm_domain::LaufId::new("l1");
    beat(&mut a, "c", &admin(), collect("l1", "h1"));
    beat(&mut a, "open", &admin(), Body::RunUpdate { id: id.clone(), persons: None, join: Some(Join::Alle), paused: None, at: None });
    let sees = |a: &mut Aktion<MemJournal>| a.snapshot(&anna(), NOW).expect("snapshot").world.gebiete.contains_key(&gebiet("h1"));
    assert!(sees(&mut a));
    let since = a.head();
    beat(&mut a, "end", &admin(), Body::RunEnd { id, at: None });
    beat(&mut a, "gone", &admin(), Body::GebietRemove { id: gebiet("h1"), base_rev: 1 });
    assert!(!sees(&mut a) && a.world().gebiet(&gebiet("h1")).is_none());
    assert!(matches!(a.catchup(&anna(), since, 100, NOW), Ok(Catchup::Resync { .. })));
    assert!(matches!(a.catchup(&admin(), since, 100, NOW), Ok(Catchup::Entries { .. })), "who hears of the deletion needs nothing more");
}

#[test]
fn giving_a_gebiet_to_another_gruppe_is_said_and_changes_what_people_may_see() {
    let mut a = furnished(Config::default());
    let before = a.sight(&anna(), NOW);
    assert_eq!(before.get(&blatt("a1")), Some(&true));
    let done = beat(&mut a, "give", &admin(), area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 1));
    assert!(done.rights_moved);
    assert_eq!(a.sight(&anna(), NOW).get(&blatt("a1")), Some(&false), "she still sees the outline and no longer the marks");
    assert!(!a
        .ctx(&anna(), NOW)
        .sees(a.world(), &Event::MarkSet { blatt: blatt("a1"), key: house(1), status: Status::Open, op: stamp(NOW, "x"), by: None, lauf: None }));
    assert!(!beat(&mut a, "rename", &admin(), area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 2)).rights_moved);
}

/// The bare rules, run next to the server with the same commands.
struct Rules {
    world: World,
    sheets: BTreeMap<BlattId, Sheet>,
    clock: ClockState,
}

impl Rules {
    fn run(&mut self, who: &Caller, body: &Body, now: u64) {
        while let Err(needed) = handle(&mut self.world, &mut self.sheets, &frame(), who, &mut self.clock, now, body) {
            self.sheets.insert(needed, Sheet::default());
        }
    }
    fn written(&self) -> BTreeMap<BlattId, Sheet> {
        self.sheets.iter().filter(|(_, s)| **s != Sheet::default()).map(|(g, s)| (g.clone(), s.clone())).collect()
    }
}

/// Every sheet the server holds or has stored, read the way a device reads it (an admin may read them all, also those of deleted Gebiete).
fn sheets_of(aktion: &mut Aktion<MemJournal>) -> BTreeMap<BlattId, Sheet> {
    let ids: Vec<BlattId> = aktion.world().gebiete.values().flat_map(|h| h.value.blaetter()).map(|(_, blatt)| blatt).collect();
    let mut out = BTreeMap::new();
    for id in ids {
        let mut sheet = Sheet::default();
        assert!(aktion.sheet(&admin(), &id, NOW).expect("sheet").page().expect("readable").lay_over(&mut sheet));
        if sheet != Sheet::default() {
            out.insert(id, sheet);
        }
    }
    out
}

#[test]
fn the_keeping_adds_nothing_to_the_rules_and_loses_nothing() {
    for seed in [3, 0xFEED, 99_991] {
        let config = Config { ring: 64, save_every: 5, part_bytes: 400, ..Config::default() };
        let mut rng = Rng(seed);
        let mut server = furnished(config.clone());
        let mut rules = Rules { world: World::default(), sheets: BTreeMap::new(), clock: ClockState { wall: 0, counter: 0, node: SERVER.into() } };
        for body in furniture() {
            rules.run(&admin(), &body, NOW);
        }
        let (people, mut now, mut cid, mut failed) = (crowd(), NOW, 0u64, 0);
        for round in 0..400 {
            now += 1 + rng.below(1_500) as u64;
            let counts = |g: &str, keys: Option<&[Key]>| held_in(|blatt| rules.sheets.get(blatt).cloned(), g, keys);
            let commands: Vec<(Caller, Body)> = (0..1 + rng.below(4))
                .map(|_| {
                    let who = rng.pick(&people).clone();
                    let body = random_body(&mut rng, &rules.world, now, &who, &counts);
                    (who, body)
                })
                .collect();
            if rng.chance(20) {
                server.journal_mut().fail_in = Some((1 + rng.below(2) as u64, Fault::Failed("injected".into())));
            }
            for (who, body) in &commands {
                cid += 1;
                server.submit(cid, who, command(&format!("c{cid}"), body.clone()), now);
            }
            let done = server.commit();
            server.journal_mut().fail_in = None;
            if done.fault.is_some() {
                failed += 1;
            } else {
                // what a reload in the middle of the beat (a failed read of a sheet) threw away did not happen for the rules either
                for ((who, body), (_, answer)) in commands.iter().zip(&done.answers) {
                    if matches!(answer.verdict, fm_domain::Verdict::Rejected { reason: Reason::Storage }) {
                        failed += 1;
                    } else {
                        rules.run(who, body, now);
                    }
                }
            }
            if rng.chance(10) {
                server.rest().expect("rest");
            }
            if rng.chance(15) {
                server = Aktion::open(server.into_journal(), frame(), config.clone()).expect("wake");
            }
            assert_eq!(server.world(), &rules.world, "seed {seed}, round {round}");
            assert_eq!(sheets_of(&mut server), rules.written(), "seed {seed}, round {round}");
        }
        assert!(failed > 10 && server.head() > 150, "seed {seed}: {failed} failed beats or reads, head {}", server.head());
    }
}

/// A whole season of Läufe has to come through a phone's network with the snapshot: 500, each with a clock that was changed 20 times.
#[test]
fn a_long_history_keeps_the_snapshot_small() {
    let mut a = quiet();
    let bare = serde_json::to_vec(&a.snapshot(&admin(), NOW).expect("snapshot")).expect("json").len();
    for n in 0..500 {
        let (began, id) = (NOW + n * 60_000 * 90, fm_domain::LaufId::new(format!("lauf-{n}")));
        let mut say = |cid: String, body: Body, at: u64| a.submit(0, &admin(), command(&cid, body), at);
        say(format!("s{n}"), run_start(id.as_str(), "a1"), began);
        for change in 1..=20u64 {
            let persons = Some(2 + (change % 2) as u16);
            say(format!("c{n}-{change}"), Body::RunUpdate { id: id.clone(), persons, join: None, paused: None, at: None }, began + change * 60_000);
        }
        say(format!("e{n}"), Body::RunEnd { id, at: None }, began + 30 * 60_000);
        assert!(a.commit().answers.iter().all(|(_, answer)| answer.verdict.is_accepted()), "Lauf {n}");
    }
    let snapshot = a.snapshot(&admin(), NOW + 60 * 24 * 60 * 60 * 1000).expect("snapshot");
    assert_eq!(snapshot.world.laeufe.len(), 500);
    let bytes = serde_json::to_vec(&snapshot).expect("json").len() - bare;
    assert!(bytes < 500_000, "{bytes} bytes before compression, {} for a Lauf", bytes / 500);
}
