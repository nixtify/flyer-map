use super::{super::Target, *};
use crate::model::search::Cmd;
use fm_domain::{GebietId, GruppeId, Key, LaufId};

fn gebiet(name: &str, sub: &str) -> Entry {
    Entry::new(Kind::Gebiet, name, sub, Target::Gebiet(GebietId::new(name)))
}

fn house(address: &str, gebiet: &str) -> Entry {
    Entry::new(Kind::House, address, gebiet, Target::House(GebietId::new(gebiet), Key::house(address)))
}

fn command(title: &str, also: &str, cmd: Cmd) -> Entry {
    Entry::new(Kind::Command, title, "", Target::Cmd(cmd)).also(also)
}

fn entries() -> Vec<Entry> {
    vec![
        gebiet("Nordstadt", "Gruppe Nord · 212 Häuser"),
        gebiet("Südviertel", "Gruppe Süd"),
        Entry::new(Kind::Gruppe, "Nord", "Gruppe · 1 Gebiet", Target::Gruppe(GruppeId::new("nord"))),
        Entry::new(Kind::Lauf, "Lauf in Nordstadt", "seit 14:05", Target::Lauf(LaufId::new("l"))),
        house("Mühlenweg 12", "Nordstadt"),
        house("Mühlenweg 14", "Nordstadt"),
        house("Am Nordhang 3", "Südviertel"),
        command("Neues Gebiet zeichnen", "anlegen erstellen", Cmd::NewGebiet),
        Entry::new(Kind::Person, "Anna Schmidt", "Mitglied", Target::Person("p-anna".into())),
    ]
}

/// Everything found, the best first and then as it stands on the screen.
fn titles_of(entries: Vec<Entry>, query: &str) -> Vec<String> {
    let part = Part::new(entries);
    let found = find([&part], query);
    found.best.into_iter().chain(found.others.into_iter().flat_map(|(_, e)| e)).map(|e| e.title).collect()
}

fn titles(query: &str) -> Vec<String> {
    titles_of(entries(), query)
}

#[test]
fn every_word_must_fit_and_numbers_narrow_a_street() {
    assert_eq!(titles("mühlenweg 14"), ["Mühlenweg 14"]);
    assert_eq!(titles("muehlen"), ["Mühlenweg 12", "Mühlenweg 14"]);
    assert!(titles("mühlenweg 99").is_empty());
    assert!(titles("xy").is_empty());
    assert!(titles("").is_empty() && titles(" - ").is_empty());
}

#[test]
fn the_order_is_name_start_word_inside_slip() {
    let all = ["Kleinster Berg", "Bergen", "Berg", "Am Bergfeld", "Lindenberg", "Bxrg"].map(|n| gebiet(n, "")).to_vec();
    assert_eq!(titles_of(all, "berg"), ["Berg", "Bergen", "Am Bergfeld", "Kleinster Berg", "Lindenberg"], "at most four under the best");
    let all = ["Bergxn", "Lindenbergen", "Am Bergen"].map(|n| gebiet(n, "")).to_vec();
    assert_eq!(titles_of(all, "bergen"), ["Am Bergen", "Lindenbergen", "Bergxn"]);
}

#[test]
fn the_whole_name_comes_before_the_start_of_another_kind() {
    let hilfe = command("Hilfe", "", Cmd::Help);
    assert_eq!(titles_of(vec![gebiet("Hilfeweiler", ""), gebiet("Hilfe Süd", ""), hilfe], "hilfe"), ["Hilfe", "Hilfe Süd", "Hilfeweiler"]);
}

#[test]
fn a_five_comes_before_a_fifty() {
    let weg = |street: &str| ["50", "51", "5a", "15", "5"].map(|n| house(&format!("{street} {n}"), "Nordstadt")).to_vec();
    assert_eq!(titles_of(weg("Gartenweg"), "Gartenweg 5"), ["Gartenweg 5", "Gartenweg 5a", "Gartenweg 50", "Gartenweg 51"]);
    // also where the street is only begun, and in another street that would stand first by its name
    let all = [weg("Am Gartenweg"), weg("Gartenweg")].concat();
    assert_eq!(titles_of(all, "garten 5")[..2], ["Am Gartenweg 5", "Gartenweg 5"]);
}

#[test]
fn the_best_stands_apart_and_the_others_by_kind() {
    let part = Part::new(entries());
    let found = find([&part], "nord");
    assert_eq!(found.best.map(|e| e.title).as_deref(), Some("Nord"), "the whole name");
    let kinds: Vec<Kind> = found.others.iter().map(|(k, _)| *k).collect();
    assert_eq!(kinds, [Kind::Gebiet, Kind::Lauf, Kind::House]);
    let many = Part::new((1..=30).map(|n| house(&format!("Weg {n}"), "Nordstadt")).collect());
    let found = find([&part, &many], "weg");
    assert_eq!(found.best.map(|e| e.title).as_deref(), Some("Weg 1"));
    let others: Vec<_> = found.others[0].1.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(others, ["Weg 2", "Weg 3", "Weg 4", "Weg 5"], "four of a kind, in the order of their numbers");
    // also when the best one is of another kind
    let found = find([&many, &Part::new(vec![gebiet("Weg", "")])], "weg");
    assert_eq!(found.others.iter().map(|(k, e)| (*k, e.len())).collect::<Vec<_>>(), [(Kind::House, 4)]);
}

#[test]
fn the_line_under_the_name_narrows_and_finds_nothing_itself() {
    let all = vec![house("Gartenweg 5", "Nordstadt"), house("Gartenweg 5", "Südviertel")];
    let part = Part::new(all);
    assert_eq!(find([&part], "gartenweg 5 süd").best.map(|e| e.sub).as_deref(), Some("Südviertel"));
    assert!(find([&part], "nordstadt").best.is_none(), "not every house of a Gebiet");
    assert!(titles("mitglied").is_empty());
}

#[test]
fn the_number_of_a_gebiet_is_not_that_of_a_house() {
    let all = vec![house("Lindenweg 49", "Ost 1"), house("Rosenweg 10", "Nordstadt"), house("Rosenweg 1", "Nordstadt")];
    assert_eq!(titles_of(all, "weg 1"), ["Rosenweg 1", "Rosenweg 10", "Lindenweg 49"]);
}

#[test]
fn commands_are_found_by_what_people_say() {
    assert_eq!(titles("gebiet anlegen"), ["Neues Gebiet zeichnen"]);
    assert_eq!(titles("erstellen"), ["Neues Gebiet zeichnen"]);
}

#[test]
fn each_word_is_held_once() {
    let part = Part::new((1..=200).map(|n| house(&format!("Mühlenweg {n}"), "Nordstadt")).collect());
    assert_eq!(part.words.len(), 202);
    assert_eq!(part.entries().len(), 200);
}

/// 20 000 addresses, as a large Aktion has them. Prints how long putting them together and a keystroke take; the bound is wide (a debug
/// build on a busy machine) and only there to notice a search that compares every address again.
#[test]
fn a_keystroke_among_twenty_thousand_addresses() {
    let parts: Vec<Part> = {
        let started = std::time::Instant::now();
        let parts: Vec<Part> = (0..50)
            .map(|g| {
                let street = |s: usize| {
                    format!(
                        "{}{}",
                        ["Garten", "Mühlen", "Berg", "Linden", "Schul", "Bahnhof", "Feld", "Wiesen", "Kirch", "Ring"][s % 10],
                        ["weg", "straße", "allee", "gasse"][(s + g) % 4]
                    )
                };
                Part::new((0..400).map(|h| house(&format!("{} {}", street(h / 40), h % 40 + 1), &format!("Gebiet {g}"))).collect())
            })
            .collect();
        eprintln!("search: 20000 addresses put together in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
        parts
    };
    let queries = ["g", "ga", "gartenweg 5", "gratenweg", "strasse", "xyzzy"];
    for query in queries {
        let started = std::time::Instant::now();
        let found = find(&parts, query);
        let took = started.elapsed();
        eprintln!("search: \"{query}\" in {:.2} ms", took.as_secs_f64() * 1e3);
        assert_eq!(found.best.is_some(), query != "xyzzy", "{query}");
        assert!(took.as_millis() < 400, "{query} took {took:?}");
    }
}
