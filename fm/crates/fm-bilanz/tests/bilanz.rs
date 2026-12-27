//! The numbers of a small Aktion that was really worked in: every state here came from commands judged as the server does.
#[path = "../../fm-domain/tests/support/mod.rs"]
mod support;

use fm_bilanz::{auswertung, feed, laeufe_csv, vergessen, verlauf, Anteil, Basis, Feed, Groesse, Koepfe, Meldung, Progress, Reihe, Verlauf, SPALTEN};
use fm_domain::{map::MapPins, Aufgabe, Body, Change, LaufId, Status, Tally, World};
use support::*;

const MIN: u64 = 60_000;
const HOUR: u64 = 60 * MIN;

/// The furnished Aktion with this many houses in its Gebiete.
fn known(houses: &[(&str, u32)]) -> Bench {
    let mut b = Bench::furnished();
    for (id, houses) in houses {
        b.world.gebiete.get_mut(&gebiet(id)).unwrap().value.map = Some(MapPins { pins: Vec::new(), engine: String::new(), houses: *houses, streets_m: None });
    }
    b
}
fn start(b: &mut Bench, lauf: &str, sheet: &str, persons: u16) {
    let Body::RunStart { run } = run_start(lauf, sheet) else { unreachable!() };
    b.ok(&admin(), Body::RunStart { run: fm_domain::LaufIn { persons, ..run } });
}
fn persons(b: &mut Bench, lauf: &str, persons: u16) {
    b.ok(&admin(), Body::RunUpdate { id: LaufId::new(lauf), persons: Some(persons), join: None, paused: None, at: None });
}
fn end(b: &mut Bench, lauf: &str) {
    b.ok(&admin(), Body::RunEnd { id: LaufId::new(lauf), at: None });
}
/// These houses are set in a Lauf now.
fn set(b: &mut Bench, sheet: &str, lauf: &str, houses: std::ops::Range<usize>, status: Status) {
    b.now += 1;
    let stamp = stamp(b.now, "admin");
    b.ok(&admin(), marks(sheet, houses.map(|n| in_lauf(lauf, mark(house(n), status, stamp.clone()))).collect()));
}
fn of(b: &Bench, sheet: &str, houses: u32) -> Verlauf {
    verlauf(&b.world, &blatt(sheet), b.sheet(sheet), houses, b.now)
}
fn percents(v: &Verlauf) -> Vec<u32> {
    v.eintraege.iter().map(|e| e.anteil.percent).chain([v.uebrige.percent]).collect()
}
fn tally(b: &Bench) -> impl Fn(&fm_domain::BlattId) -> Option<Tally> + '_ {
    |blatt| Some(b.sheets.get(blatt).map(|s| s.tally()).unwrap_or_default())
}
fn the_feed(b: &Bench) -> Feed<'_> {
    feed(&b.world, Aufgabe::Verteilen, tally(b))
}

/// The owner's example, and that a correction moves a share instead of adding one.
#[test]
fn the_shares_of_the_laeufe_are_the_progress() {
    let mut b = known(&[]);
    start(&mut b, "l1", "a1", 3);
    set(&mut b, "a1", "l1", 0..10, Status::Completed);
    end(&mut b, "l1");
    b.now += 2 * HOUR;
    start(&mut b, "l2", "a1", 2);
    set(&mut b, "a1", "l2", 10..21, Status::Completed);
    set(&mut b, "a1", "l2", 21..23, Status::NotDeliverable);
    set(&mut b, "a1", "l2", 30..34, Status::Later);
    let v = of(&b, "a1", 100);
    assert_eq!((v.stand.percent(), percents(&v)), (23, vec![10, 13, 0]));
    assert_eq!(v.eintraege[1].anteil, Anteil { done: 11, nope: 2, percent: 13 });
    assert_eq!(v.eintraege.iter().map(|e| e.under_way).collect::<Vec<_>>(), [false, true]);

    // four of the first Lauf are done again in the second, one is opened again
    set(&mut b, "a1", "l2", 0..4, Status::Completed);
    set(&mut b, "a1", "l2", 4..5, Status::Open);
    let v = of(&b, "a1", 100);
    assert_eq!((v.stand.percent(), percents(&v)), (22, vec![5, 17, 0]));
    // and in thirds the rounding does not show either
    let v = of(&b, "a1", 37);
    assert_eq!(percents(&v).iter().sum::<u32>(), v.stand.percent());
}

#[test]
fn what_no_lauf_here_did_is_said_as_the_rest() {
    let mut b = known(&[]);
    start(&mut b, "l1", "a1", 3);
    start(&mut b, "elsewhere", "a2", 3);
    set(&mut b, "a1", "l1", 0..2, Status::Completed);
    set(&mut b, "a2", "elsewhere", 5..8, Status::Completed);
    // as after a hand-over between two Gebiete, and a mark without any Lauf
    let mut sheet = b.sheet("a1").clone();
    sheet.merge(b.sheet("a2").clone());
    let mut bare = sheet.marks[&house(0)].clone();
    bare.lauf = None;
    sheet.marks.insert(house(9), bare);
    let v = verlauf(&b.world, &blatt("a1"), &sheet, 10, b.now);
    assert_eq!((percents(&v), v.uebrige.done, v.stand.percent()), (vec![20, 40], 4, 60));
}

/// What the map says of single houses is what the timeline counts.
#[test]
fn a_house_is_settled_by_the_lauf_its_share_counts_for() {
    let mut b = known(&[]);
    start(&mut b, "l1", "a1", 3);
    set(&mut b, "a1", "l1", 0..4, Status::Completed);
    end(&mut b, "l1");
    b.now += MIN;
    start(&mut b, "l2", "a1", 3);
    set(&mut b, "a1", "l2", 3..5, Status::NotDeliverable);
    set(&mut b, "a1", "l2", 5..6, Status::Later);
    set(&mut b, "a1", "l2", 0..1, Status::Open);
    let mut sheet = b.sheet("a1").clone();
    let mut bare = sheet.marks[&house(1)].clone();
    bare.lauf = Some(LaufId::new("somebody else's"));
    sheet.marks.insert(house(6), bare);
    let settled = |world: &World| {
        let reihe = Reihe::of(world, &blatt("a1"));
        (0..8).map(|i| reihe.settled_by(sheet.marks.get(&house(i)))).collect::<Vec<_>>()
    };
    let (first, second) = (Some(Some(0)), Some(Some(1)));
    let by = settled(&b.world);
    assert_eq!(by, [None, first, first, second, second, None, Some(None), None]);
    let v = verlauf(&b.world, &blatt("a1"), &sheet, 8, b.now);
    let count = |who| by.iter().filter(|s| **s == who).count() as u32;
    assert_eq!([count(first), count(second), count(Some(None))], [v.eintraege[0].anteil.done, v.eintraege[1].anteil.nope, v.uebrige.done]);

    // the word that all is done settles the others, by no Lauf
    b.world.fertig.insert(blatt("a1"), fm_domain::Fertig { at: b.now, laeufe: Vec::new(), geschaetzt: 0 });
    assert_eq!(settled(&b.world), [Some(None), first, first, second, second, Some(None), Some(None), Some(None)]);
}

/// Two hours with three people and one with four are ten hours of work; a Lauf somebody forgot counts to its last house.
#[test]
fn the_time_is_that_of_the_people_who_were_out() {
    let mut b = known(&[]);
    start(&mut b, "l1", "a1", 3);
    for n in 1..=4 {
        b.now = NOW + n * 30 * MIN - 1;
        set(&mut b, "a1", "l1", n as usize..n as usize + 1, Status::Completed);
    }
    persons(&mut b, "l1", 4);
    for n in 5..=6 {
        b.now = NOW + n * 30 * MIN - 1;
        set(&mut b, "a1", "l1", n as usize..n as usize + 1, Status::Completed);
    }
    persons(&mut b, "l1", 1);
    b.now += 5 * HOUR;
    end(&mut b, "l1");
    let v = of(&b, "a1", 10);
    let e = &v.eintraege[0];
    assert_eq!((e.time.ran, e.time.persons, e.persons), (3 * HOUR, 10 * HOUR, 4));
    assert_eq!((e.started_at, e.until), (NOW, NOW + 3 * HOUR));
}

#[test]
fn the_feed_counts_every_house_once() {
    let mut b = known(&[("a1", 10), ("a2", 30), ("h", 8), ("h1", 3)]);
    start(&mut b, "l1", "a1", 3);
    set(&mut b, "a1", "l1", 0..10, Status::Completed);
    start(&mut b, "l2", "a1", 3);
    start(&mut b, "l3", "a1", 3);
    end(&mut b, "l3");
    b.now += MIN;
    end(&mut b, "l1");
    let f = the_feed(&b);
    assert_eq!((f.gesamt.percent(), f.gesamt.houses, f.unbekannt), (25, 40, 0), "what is collected only is not in it");
    let a1 = f.gebiete.iter().find(|z| z.gebiet.id == gebiet("a1")).unwrap();
    assert_eq!(a1.laeufe.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["l1", "l3"], "what ended last first, none under way");
    assert_eq!(a1.unterwegs, Some(3), "l2 is still out");
    assert_eq!(f.laeufe().iter().map(|(g, l)| (g.id.as_str(), l.id.as_str())).collect::<Vec<_>>(), [("a1", "l1"), ("a1", "l3")]);
    assert!(f.gebiete.iter().filter(|z| z.gebiet.id != gebiet("a1")).all(|z| z.unterwegs.is_none()));

    // collecting: the sub-area lies in the main area, h2 and the second sheets of a1 and a2 are open
    start(&mut b, "c", "h1", 1);
    set(&mut b, "h1", "c", 0..3, Status::Completed);
    let f = feed(&b.world, Aufgabe::Einsammeln, tally(&b));
    let h = f.gebiete.iter().find(|z| z.gebiet.id == gebiet("h")).unwrap();
    assert_eq!((h.stand.unwrap(), h.teile.len(), h.mindestens), (Progress { houses: 8, done: 3, ..Progress::default() }, 2, false));
    assert_eq!((f.gebiete.len(), f.gesamt), (3, Progress { houses: 48, done: 3, ..Progress::default() }));

    // by day the Läufe of the sub-areas stand among those of the others, the latest first
    b.now += MIN;
    end(&mut b, "c");
    b.now += MIN;
    start(&mut b, "a", "a1", 1);
    b.now += MIN;
    end(&mut b, "a");
    let f = feed(&b.world, Aufgabe::Einsammeln, tally(&b));
    assert_eq!(f.laeufe().iter().map(|(g, _)| g.id.as_str()).collect::<Vec<_>>(), ["h1"], "a is a Lauf of the other task");
    let f = the_feed(&b);
    assert_eq!(f.laeufe().iter().map(|(_, l)| l.id.as_str()).collect::<Vec<_>>(), ["a", "l1", "l3"]);

    // the same three were marked in the main area before it was cut
    set(&mut b, "h", "c", 0..3, Status::Completed);
    let f = feed(&b.world, Aufgabe::Einsammeln, tally(&b));
    assert_eq!((f.gesamt.done, f.gebiete.iter().map(|z| z.mindestens).collect::<Vec<_>>()), (3, vec![false, false, true]), "three of the main area, or more");
}

/// Eight houses in less than an hour of one person say nothing about the next hour.
#[test]
fn there_is_no_pace_before_an_hour_of_work() {
    let mut b = known(&[]);
    start(&mut b, "l", "a1", 1);
    set(&mut b, "a1", "l", 0..8, Status::Completed);
    b.now = NOW + HOUR - 1;
    end(&mut b, "l");
    let summe = auswertung(&b.world, Aufgabe::Verteilen).gesamt;
    assert_eq!((summe.basis.houses, summe.houses_per_hour()), (8, None));
}

#[test]
fn a_gebiet_without_a_map_is_named_and_not_counted() {
    let mut b = known(&[("a1", 10)]);
    start(&mut b, "l", "a2", 1);
    set(&mut b, "a2", "l", 0..9, Status::Completed);
    let f = the_feed(&b);
    assert_eq!((f.gesamt, f.unbekannt), (Progress { houses: 10, ..Progress::default() }, 1));
}

/// A member may know the Läufe of another Gruppe and not how far its Gebiet is.
#[test]
fn what_the_person_may_not_read_is_not_said_to_be_empty() {
    let mut b = known(&[("a1", 10), ("a2", 10)]);
    start(&mut b, "l", "a2", 1);
    set(&mut b, "a2", "l", 0..10, Status::Completed);
    end(&mut b, "l");
    let f = feed(&b.world, Aufgabe::Verteilen, |blatt| if *blatt == support::blatt("a2") { None } else { tally(&b)(blatt) });
    let a2 = f.gebiete.iter().find(|z| z.gebiet.id == gebiet("a2")).unwrap();
    assert_eq!((a2.stand, a2.laeufe.len(), f.gesamt.houses, f.unbekannt), (None, 1, 10, 1));
}

/// A phone that was offline brings an earlier end; and who is counted while nobody is out was never out.
#[test]
fn nothing_counts_after_the_end_or_in_a_silence() {
    let mut b = known(&[]);
    start(&mut b, "l1", "a1", 3);
    for (n, at) in [(1, 10), (2, 90), (3, 180)] {
        b.now = NOW + at * MIN - 1;
        set(&mut b, "a1", "l1", n..n + 1, Status::Completed);
    }
    b.now = NOW + 185 * MIN;
    end(&mut b, "l1");
    b.ok(&admin(), Body::RunEnd { id: LaufId::new("l1"), at: Some(NOW + 60 * MIN) });
    let e = &of(&b, "a1", 10).eintraege[0];
    assert_eq!((e.until, e.time.ran), (NOW + 60 * MIN, 60 * MIN));

    let mut b = known(&[]);
    start(&mut b, "l1", "a1", 3);
    b.now = NOW + 30 * MIN - 1;
    set(&mut b, "a1", "l1", 1..2, Status::Completed);
    b.now = NOW + 300 * MIN;
    persons(&mut b, "l1", 40);
    b.now += MIN;
    end(&mut b, "l1");
    let e = &of(&b, "a1", 10).eintraege[0];
    assert_eq!((e.persons, e.until, e.time.ran), (3, NOW + 30 * MIN, 30 * MIN));
    assert_eq!(auswertung(&b.world, Aufgabe::Verteilen).personen.into_iter().collect::<Vec<_>>(), [(3, 1)]);
}

/// Nord: 2 h with 3 people, 60 houses, and an hour that was guessed. Süd: 1 h with 2 people, 10 houses. One is still under way.
fn worked() -> Bench {
    let mut b = known(&[]);
    start(&mut b, "l1", "a1", 3);
    b.now = NOW + HOUR - 1;
    set(&mut b, "a1", "l1", 0..30, Status::Completed);
    b.now = NOW + 2 * HOUR - 1;
    set(&mut b, "a1", "l1", 30..60, Status::Completed);
    end(&mut b, "l1");
    start(&mut b, "l2", "a1", 1);
    end(&mut b, "l2");
    b.ok(&admin(), Body::RunEstimate { id: LaufId::new("l2"), ran: HOUR });
    start(&mut b, "l3", "a2", 2);
    b.now += HOUR - 1;
    set(&mut b, "a2", "l3", 0..10, Status::Completed);
    end(&mut b, "l3");
    start(&mut b, "running", "a2", 9);
    b.now += HOUR;
    b
}

#[test]
fn the_sums_per_gruppe() {
    let a = auswertung(&worked().world, Aufgabe::Verteilen);
    let of = |g: &str| a.gruppen[&Some(gruppe(g))];
    let (nord, sued) = (of("nord"), of("sued"));
    assert_eq!((nord.laeufe, nord.geschaetzte, nord.houses, nord.time.ran, nord.time.persons), (2, 1, 60, 3 * HOUR, 7 * HOUR));
    assert_eq!((nord.basis.laeufe, nord.basis.geschaetzte), (2, 1));
    assert_eq!((sued.laeufe, sued.geschaetzte, sued.houses, sued.time.persons), (1, 0, 10, 2 * HOUR));
    assert_eq!(sued.houses_per_hour(), Some(5.0));
    assert_eq!((a.gesamt.laeufe, a.gesamt.houses, a.gesamt.time.persons), (3, 70, 9 * HOUR));
    assert_eq!(a.personen.into_iter().collect::<Vec<_>>(), [(1, 1), (2, 1), (3, 1)]);
    assert_eq!(a.gebiete.keys().map(|g| g.as_str()).collect::<Vec<_>>(), ["a1", "a2"]);
}

/// Whoever collects often marks nothing: their hours say nothing about houses per hour. Whoever distributes and finds nobody was slow.
#[test]
fn a_lauf_that_says_nothing_about_the_pace_is_left_out_of_it() {
    let mut b = known(&[]);
    for (lauf, sheet) in [("silent", "h1"), ("marked", "h2"), ("empty", "a1")] {
        start(&mut b, lauf, sheet, 1);
    }
    set(&mut b, "h2", "marked", 0..8, Status::Completed);
    b.now = NOW + HOUR;
    for lauf in ["silent", "marked", "empty"] {
        end(&mut b, lauf);
    }
    let collected = auswertung(&b.world, Aufgabe::Einsammeln).gesamt;
    assert_eq!((collected.laeufe, collected.time.persons, collected.basis), (2, 2 * HOUR, Basis { laeufe: 1, geschaetzte: 0, houses: 8, persons: HOUR }));
    assert_eq!(collected.houses_per_hour(), Some(8.0));
    assert_eq!(auswertung(&b.world, Aufgabe::Verteilen).gesamt.houses_per_hour(), Some(0.0));
    assert_eq!(auswertung(&known(&[]).world, Aufgabe::Verteilen).gesamt.houses_per_hour(), None);
}

#[test]
fn the_table_of_the_laeufe() {
    let koepfe = Koepfe {
        spalten: ["Gebiet", "Gruppe", "Beginn", "Bis", "Minuten", "Geschätzt", "Personen", "Stunden", "Häuser", "Hinweis"],
        ohne_gruppe: "-",
        vergessen: "vergessen",
    };
    let table = laeufe_csv(&worked().world, Aufgabe::Verteilen, &koepfe, |at| ((at - NOW) / MIN).to_string());
    let lines: Vec<&str> = table.split("\r\n").collect();
    assert_eq!(lines[0], "\u{feff}Gebiet;Gruppe;Beginn;Bis;Minuten;Geschätzt;Personen;Stunden;Häuser;Hinweis");
    assert_eq!(lines[1..], ["Gebiet a1;NORD;0;120;120;0;3;6,00;60;", "Gebiet a1;NORD;120;120;60;60;1;1,00;0;", "Gebiet a2;SUED;120;180;60;0;2;2,00;10;", ""]);
}

/// Who collects need not mark anything, so a Lauf nobody ended runs on through the nights. Its houses were done, its hours were not worked.
#[test]
fn a_forgotten_lauf_keeps_its_houses_and_loses_its_time() {
    let mut b = known(&[]);
    start(&mut b, "forgotten", "h1", 1);
    start(&mut b, "good", "h2", 2);
    set(&mut b, "h1", "forgotten", 0..5, Status::Completed);
    set(&mut b, "h2", "good", 0..8, Status::Completed);
    b.now = NOW + 12 * HOUR - 1;
    end(&mut b, "good");
    assert!(!vergessen(&b.world.laeufe[&LaufId::new("good")]), "a very long day");
    b.now = NOW + 72 * HOUR;
    let running = &of(&b, "h1", 10).eintraege[0];
    assert!(running.under_way && !running.vergessen, "it can still be ended for when it was over");
    end(&mut b, "forgotten");
    assert!(of(&b, "h1", 10).eintraege[0].vergessen);
    let a = auswertung(&b.world, Aufgabe::Einsammeln).gesamt;
    assert_eq!((a.laeufe, a.vergessene, a.houses, a.time.ran, a.basis.laeufe, a.basis.houses), (2, 1, 13, 12 * HOUR - 1, 1, 8));
    let koepfe = Koepfe { spalten: [""; SPALTEN], ohne_gruppe: "-", vergessen: "vergessen" };
    let table = laeufe_csv(&b.world, Aufgabe::Einsammeln, &koepfe, |_| String::new());
    let forgotten: Vec<&str> = table.split("\r\n").filter(|line| line.ends_with(";vergessen")).collect();
    assert_eq!(forgotten, ["Gebiet h1;'-;;;;;1;;5;vergessen"], "no sum in a spreadsheet takes its time in");

    // set right: it was over after two hours
    let id = LaufId::new("forgotten");
    let uhr = vec![Change { at: NOW, persons: 1, paused: false }];
    b.ok(&admin(), Body::RunCorrect { seen: b.world.laeufe[&id].changes(), id, uhr, ended_at: Some(NOW + 2 * HOUR) });
    let a = auswertung(&b.world, Aufgabe::Einsammeln).gesamt;
    assert_eq!((a.vergessene, a.basis.laeufe, a.basis.houses), (0, 2, 13));
}

/// Three days of two hours each, with the nights as breaks, were worked.
#[test]
fn a_long_lauf_with_breaks_was_not_forgotten() {
    let mut b = known(&[]);
    start(&mut b, "l", "h1", 1);
    set(&mut b, "h1", "l", 0..1, Status::Completed);
    b.now = NOW;
    let pause =
        |b: &mut Bench, paused: bool| b.ok(&admin(), Body::RunUpdate { id: LaufId::new("l"), persons: None, join: None, paused: Some(paused), at: None });
    for _ in 0..2 {
        b.now += 7 * HOUR;
        pause(&mut b, true);
        b.now += 17 * HOUR;
        pause(&mut b, false);
    }
    b.now += 7 * HOUR;
    end(&mut b, "l");
    let e = &of(&b, "h1", 10).eintraege[0];
    assert_eq!((e.vergessen, e.time.ran), (false, 21 * HOUR));
}

/// That somebody joined or left is no break: the clock went on.
#[test]
fn a_lauf_is_forgotten_also_when_its_people_changed_on_the_way() {
    let mut b = known(&[]);
    start(&mut b, "l", "h1", 1);
    b.now += 7 * HOUR;
    persons(&mut b, "l", 2);
    b.now += 5 * HOUR;
    end(&mut b, "l");
    assert!(vergessen(&b.world.laeufe[&LaufId::new("l")]));
}

/// Where silence is a break, a Lauf that ran so long was worked in all along.
#[test]
fn a_long_day_of_distributing_was_not_forgotten() {
    let mut b = known(&[]);
    start(&mut b, "l", "a1", 1);
    for n in 1..=26 {
        b.now = NOW + n * HOUR / 2;
        set(&mut b, "a1", "l", n as usize..n as usize + 1, Status::Completed);
    }
    end(&mut b, "l");
    let e = &of(&b, "a1", 100).eintraege[0];
    assert!(!e.vergessen && e.time.ran >= 13 * HOUR, "{e:?}");
}

/// "Gebiet fertig" marks no house, and is all the same what the group goes by.
#[test]
fn what_is_said_to_be_done_as_a_whole_is_done() {
    let mut b = known(&[("h", 20), ("h1", 10), ("h2", 10)]);
    start(&mut b, "l", "h1", 1);
    set(&mut b, "h1", "l", 0..3, Status::Completed);
    set(&mut b, "h1", "l", 3..4, Status::NotDeliverable);
    set(&mut b, "h1", "l", 4..6, Status::Later);
    b.now = NOW + HOUR;
    let before = of(&b, "h1", 10);
    b.ok(&admin(), fertig("h1", true));
    let v = of(&b, "h1", 10);
    assert_eq!((v.stand.percent(), v.stand.nope, v.stand.open(), percents(&v)), (100, 1, 0, vec![40, 0]));
    assert_eq!(v.meldung, Some(Meldung { at: b.now, geschaetzt: 0, anteil: Anteil { done: 6, nope: 0, percent: 60 } }));
    let f = feed(&b.world, Aufgabe::Einsammeln, tally(&b));
    let h = f.gebiete.iter().find(|z| z.gebiet.id == gebiet("h")).unwrap();
    assert_eq!((h.stand.unwrap().percent(), h.teile.iter().map(|z| z.gemeldet.is_some()).collect::<Vec<_>>()), (50, vec![true, false]));
    b.ok(&admin(), fertig("h1", false));
    let v = of(&b, "h1", 10);
    assert_eq!((v.stand, v.meldung), (before.stand, None), "taken back everything is as it was");
}

/// Two Gebiete lie side by side; what is cut out of one for collecting adds no ground.
#[test]
fn how_large_all_is_together() {
    let mut b = known(&[("a1", 10), ("a2", 10), ("h", 10), ("h1", 5)]);
    let mut streets = |id: &str, m: Option<u32>| b.world.gebiete.get_mut(&gebiet(id)).unwrap().value.map.as_mut().unwrap().streets_m = m;
    streets("a1", Some(1_500));
    streets("a2", Some(700));
    let one = |b: &Bench, id: &str| Groesse::of(b.world.gebiet(&gebiet(id)).unwrap());
    let all = the_feed(&b).groesse;
    assert_eq!(all.streets_m, Some(2_200));
    assert!((all.area_m2 - one(&b, "a1").area_m2 - one(&b, "a2").area_m2).abs() < 1.0 && one(&b, "a1").area_m2 > 1_000.0);
    b.world.gebiete.get_mut(&gebiet("a2")).unwrap().value.map.as_mut().unwrap().streets_m = None;
    assert_eq!(the_feed(&b).groesse.streets_m, None, "a sum that lacks one would be too small");
    let collected = feed(&b.world, Aufgabe::Einsammeln, tally(&b)).groesse.area_m2;
    let main: f64 = ["a1", "a2", "h"].map(|id| one(&b, id).area_m2).iter().sum();
    assert!((collected - main).abs() < 1.0, "its sub-areas lie inside it");
}

/// A Lauf taken back is no work done: it neither drags the average down nor stands in the lists, until it counts again.
#[test]
fn a_lauf_taken_back_is_in_no_number() {
    let mut b = known(&[("a1", 20)]);
    start(&mut b, "l1", "a1", 3);
    set(&mut b, "a1", "l1", 0..10, Status::Completed);
    b.now += HOUR;
    end(&mut b, "l1");
    let seen = |b: &Bench| {
        (
            auswertung(&b.world, Aufgabe::Verteilen).gesamt.laeufe,
            the_feed(b).gebiete.iter().map(|z| z.laeufe.len()).sum::<usize>(),
            of(b, "a1", 20).eintraege.iter().map(|e| e.anteil.done).sum::<u32>(),
        )
    };
    let taken_back = |b: &Bench| (the_feed(b).zurueck(), fm_bilanz::zurueckgenommen(&b.world, Aufgabe::Verteilen).count());
    let before = seen(&b);
    assert_eq!((before, taken_back(&b)), ((1, 1, 10), (0, 0)));
    b.ok(&admin(), Body::RunWithdraw { id: LaufId::new("l1"), gilt: false });
    assert_eq!((seen(&b), taken_back(&b)), ((0, 0, 0), (1, 1)), "that it was there is still said");
    assert!(of(&b, "a1", 20).eintraege[0].zurueck, "its timeline still tells of it: from there it is brought back");
    b.ok(&admin(), Body::RunWithdraw { id: LaufId::new("l1"), gilt: true });
    assert_eq!(seen(&b), before);
}
