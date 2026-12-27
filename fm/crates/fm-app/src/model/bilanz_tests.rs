//! The words of the Bilanz (`model/bilanz.rs`).
use super::*;
use fm_bilanz::{Anteil, Basis};
use fm_domain::{map::MapPins, Art, Aufgabe, Join, LaufStatus};

fn at(ms: u64) -> Moment {
    Moment { year: 2026, month: 12, day: 1 + ms as u32, hour: 9, minute: 5 }
}
fn eintrag(lauf: &str, started_at: u64, houses: u32, percent: u32, geschaetzt: u64) -> Eintrag {
    Eintrag {
        lauf: LaufId::new(lauf),
        gruppe: None,
        started_at,
        until: started_at,
        under_way: false,
        time: LaufTime { ran: 95 * 60_000, persons: 0, geschaetzt },
        vergessen: false,
        name: None,
        zurueck: false,
        persons: 3,
        anteil: Anteil { done: houses, nope: 0, percent },
    }
}

fn gebiet(id: &str, name: &str, houses: Option<u32>) -> Gebiet {
    Gebiet {
        id: GebietId::new(id),
        art: Art::Austeilen,
        gruppe: None,
        einsammeln: None,
        parent: None,
        name: name.into(),
        ring: Vec::new(),
        rev: 1,
        uebernommen: None,
        map: houses.map(|houses| MapPins { pins: Vec::new(), engine: String::new(), houses, streets_m: None }),
    }
}

#[test]
fn numbers_as_people_write_them() {
    assert_eq!([0, 999, 1_248, 40_000, 1_000_000].map(number), ["0", "999", "1.248", "40.000", "1.000.000"]);
    assert_eq!([0.0, 3.52, 4.0, 9.94, 9.96, 17.6].map(rough), ["0", "3,5", "4", "9,9", "10", "18"]);
    assert_eq!(at(21).table(), "2026-12-22 09:05");
}

#[test]
fn the_timeline_is_newest_first_with_the_rest_at_its_foot() {
    let v = Verlauf {
        stand: Progress::default(),
        eintraege: vec![eintrag("a", 0, 10, 10, 0), eintrag("b", 3, 1, 0, 1)],
        meldung: None,
        uebrige: Anteil { done: 2, nope: 3, percent: 5 },
    };
    let points = punkte(&v, true, at(21), at);
    let said: Vec<_> = points.iter().map(|p| (p.title.as_str(), p.line.as_str(), p.plus.as_deref(), p.houses)).collect();
    assert_eq!(
        said,
        [
            ("4.12., 09:05", "3 Personen · etwa 1\u{a0}h\u{a0}35\u{a0}min", Some("unter 1 %"), 1),
            ("1.12., 09:05", "3 Personen · 1\u{a0}h\u{a0}35\u{a0}min", Some("+10 %"), 10),
            ("Ohne Lauf", "", Some("+5 %"), 5),
        ]
    );
    let points = punkte(&v, false, at(21), at);
    assert!(points.len() == 2 && points.iter().all(|p| p.plus.is_none()), "without the marks no share is said, also no 0 %");
}

#[test]
fn the_feed_puts_what_is_open_first_and_says_what_it_does_not_know() {
    let all = [gebiet("1", "West", Some(10)), gebiet("2", "alt", None), gebiet("3", "Ost", Some(1_300)), gebiet("4", "Teil", Some(5))];
    let zeile = |i: usize, stand, mindestens, teile| Zeile {
        gebiet: &all[i],
        stand,
        mindestens,
        gemeldet: None,
        laeufe: Vec::new(),
        zurueck: usize::from(i == 2),
        unterwegs: (i == 0).then_some(3),
        teile,
    };
    let done = |houses, done| Some(Progress { houses, done, ..Progress::default() });
    let feed = Feed {
        gebiete: vec![
            zeile(0, done(10, 10), false, Vec::new()),
            zeile(1, None, false, Vec::new()),
            zeile(2, done(1_300, 1_000), true, vec![zeile(3, None, false, Vec::new())]),
        ],
        ..Feed::default()
    };
    assert_eq!(feed_line(&feed), "mindestens 0 von 0 Häusern", "one Gebiet that may be further makes the sum a lower bound");
    let rows = feed_rows(&feed, Aufgabe::Verteilen, at);
    let said = |rows: &[FeedRow]| rows.iter().map(|r| format!("{}: {} ({:?})", r.name, r.line, r.percent)).collect::<Vec<_>>();
    assert_eq!(
        said(&rows.open),
        [
            "alt: Häuser noch nicht ermittelt · Noch kein Lauf (None)",
            "Ost: mindestens 1.000 von 1.300 Häusern · 1 Lauf, zählt nicht mit (Some(76))",
            "Teil: in Ost · Stand nicht bekannt · Noch kein Lauf (None)",
        ]
    );
    assert_eq!(said(&rows.done), ["West: Läuft · 3 Personen (Some(100))"]);
    assert_eq!(said(&rows.clone().fitting("teil").open), ["Teil: in Ost · Stand nicht bekannt · Noch kein Lauf (None)"]);
    assert!(rows.clone().fitting("teil").done.is_empty());
    let chosen = |id: Option<&str>| rows.chosen(id.map(GebietId::new).as_ref()).map(|row| row.name.as_str());
    assert_eq!(chosen(Some("1")), Some("West"), "one that is done can stand beside the feed too");
    assert_eq!((chosen(None), chosen(Some("gone"))), (Some("alt"), Some("alt")), "else the first");
    assert_eq!(FeedRows::default().chosen(None), None);
}

#[test]
fn by_day_the_latest_lauf_comes_first() {
    let (west, ost) = (gebiet("1", "West", None), gebiet("2", "Ost", None));
    let lauf = |id: &str, gebiet: &Gebiet, ended_at: u64, houses: u32| Lauf {
        id: LaufId::new(id),
        blatt: BlattId::own(&gebiet.id),
        name: None,
        gruppe: None,
        persons: 2,
        join: Join::Team,
        status: LaufStatus::Ended,
        started_at: 0,
        ended_at: Some(ended_at),
        uhr: Vec::new(),
        regung: None,
        geschaetzt: 0,
        zurueck: None,
        auch: Default::default(),
        houses,
        mit: Vec::new(),
        by: String::new(),
        rev: 1,
    };
    let (a, b, mut c) = (lauf("a", &west, 1, 1_041), lauf("b", &ost, 3, 0), lauf("c", &west, 3, 7));
    c.name = Some("Samstagsrunde".into());
    let zeile = |gebiet, laeufe| Zeile { gebiet, stand: None, mindestens: false, gemeldet: None, laeufe, zurueck: 0, unterwegs: None, teile: Vec::new() };
    let feed = Feed { gebiete: vec![zeile(&west, vec![&c, &a]), zeile(&ost, vec![&b])], ..Feed::default() };
    assert_eq!(lately(&feed), Some(ost.id.clone()), "the latest Lauf");
    let mut out = feed.clone();
    out.gebiete[0].unterwegs = Some(1);
    assert_eq!(lately(&out), Some(west.id.clone()), "somebody is out there now");
    assert_eq!(lately(&Feed::default()), None);
    let rows = lauf_rows(&feed, at(3), at);
    let said: Vec<_> = rows.iter().map(|r| (r.tag.as_str(), r.name.as_str(), r.lauf.as_str(), r.houses)).collect();
    assert_eq!(said, [("Heute", "Ost", "b", 0), ("Heute", "West", "c", 7), ("2.12.", "West", "a", 1_041)]);
    assert!(rows[0].line.starts_with("2 Personen · "), "{}", rows[0].line);
    assert!(rows[1].line.starts_with("Samstagsrunde · 2 Personen · "), "its name in front: {}", rows[1].line);
}

#[test]
fn a_pace_is_said_with_what_it_rests_on() {
    let hour = HOUR_MS as u64;
    let summe = |houses, persons, geschaetzte| Summe { basis: Basis { laeufe: 5, geschaetzte, houses, persons }, ..Summe::default() };
    let nord = vergleich("Nord".into(), &summe(315, 21 * hour, 0));
    assert_eq!((nord.line.as_str(), nord.pace.as_deref()), ("315 Häuser, 21 h, 5 Läufe", Some("15")));
    assert_eq!(vergleich("Süd".into(), &summe(315, 21 * hour, 1)).pace.as_deref(), Some("≈ 15"));
    assert_eq!(vergleich("West".into(), &summe(10, hour / 12, 0)).pace, None, "five minutes say nothing");
}

#[test]
fn a_lauf_says_its_day_unless_it_is_today() {
    let today = at(21);
    assert_eq!(lauf_when(21, None, today, at), "seit 09:05");
    assert_eq!(lauf_when(20, None, today, at), "seit 21.12., 09:05");
    assert_eq!(lauf_when(21, Some(21), today, at), "09:05 bis 09:05");
    assert_eq!(lauf_when(14, Some(14), today, at), "15.12., 09:05 bis 09:05");
    assert_eq!(lauf_when(14, Some(15), today, at), "15.12., 09:05 bis 16.12., 09:05");
    assert_eq!([21, 14].map(|began| lauf_began(began, today, at)), ["09:05", "15.12."]);
    let next_year = Moment { year: 2027, ..today };
    assert_eq!(lauf_when(21, Some(21), next_year, at), "22.12., 09:05 bis 09:05", "the same day of another year is not today");
}

#[test]
fn the_timeline_says_what_is_no_ordinary_lauf() {
    let v = Verlauf {
        eintraege: vec![Eintrag { vergessen: true, ..eintrag("a", 0, 1, 1, 0) }, Eintrag { under_way: true, ..eintrag("b", 3, 1, 1, 0) }],
        meldung: Some(Meldung { at: 5, geschaetzt: 7_200_000, anteil: Anteil { done: 90, nope: 0, percent: 98 } }),
        ..Verlauf::default()
    };
    let said = |today| punkte(&v, true, today, at).into_iter().map(|p| format!("{}: {} {}", p.title, p.line, p.plus.unwrap_or_default())).collect::<Vec<_>>();
    assert_eq!(
        said(at(5)),
        [
            "6.12., 09:05: als Ganzes fertig gemeldet · etwa 2\u{a0}h\u{a0}00\u{a0}min +98 %",
            "Läuft seit 4.12., 09:05: 3 Personen · 1\u{a0}h\u{a0}35\u{a0}min +1 %",
            "1.12., 09:05: 3 Personen · nicht beendet +1 %",
        ]
    );
    assert!(said(at(3))[1].starts_with("Läuft seit 09:05"), "today needs no day");
}

#[test]
fn the_bar_and_the_points_have_the_same_colours() {
    let v = Verlauf {
        eintraege: vec![eintrag("a", 0, 10, 10, 0), eintrag("b", 1, 0, 0, 0), eintrag("c", 2, 20, 20, 0)],
        uebrige: Anteil { done: 5, nope: 0, percent: 5 },
        ..Verlauf::default()
    };
    assert_eq!(teile(&v), [(10, 1), (20, 3), (5, NEUTRAL)], "one that settled nothing has no part");
    assert_eq!(punkte(&v, true, at(3), at).iter().map(|p| p.farbe).collect::<Vec<_>>(), [3, 2, 1, NEUTRAL]);
}

#[test]
fn the_comparison_names_what_was_left_out() {
    let line = |laeufe, vergessene| vergleich("Ost".into(), &Summe { vergessene, basis: Basis { laeufe, ..Basis::default() }, ..Summe::default() }).line;
    assert!(!line(1, 0).contains("vergessen"));
    assert!(line(1, 1).ends_with(" · 1 vergessener Lauf ohne Zeit"));
    assert_eq!(line(0, 2), "2 vergessene Läufe ohne Zeit", "no row of zeros");
}

#[test]
fn how_large_it_is_in_words() {
    let line = |streets_m, area_m2| groesse(&Groesse { area_m2, streets_m });
    assert_eq!(line(Some(12_440), 1_824_000.0), "12,4\u{a0}km Straßen · 1,82\u{a0}km²");
    assert_eq!(line(Some(840), 34_000.0), "840\u{a0}m Straßen · 3,4\u{a0}ha");
    assert_eq!(line(None, 34_000.0), "3,4\u{a0}ha", "nobody counted them: no 0 m");
}
