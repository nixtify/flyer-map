//! The ended Läufe as a table that a German Excel opens with a double click: semicolons, decimal commas, and a mark at the start that says UTF-8.
use crate::{auswertung::HOUR_MS, counts_until, ended, most_persons, vergessen};
use fm_domain::{Aufgabe, Lauf, World};

pub const SPALTEN: usize = 10;

/// The words of the table, in the language of whoever saves it. The columns: Gebiet, Gruppe, begin, until when it counts, minutes it ran, minutes of these that were
/// guessed, people (the most at once), hours of all people together, houses, and a
/// word where the Lauf was most likely forgotten: its time says nothing, so those cells are empty and no sum in the spreadsheet takes it in.
pub struct Koepfe<'a> {
    pub spalten: [&'a str; SPALTEN],
    pub ohne_gruppe: &'a str,
    pub vergessen: &'a str,
}

/// One line per ended Lauf of the task, oldest first. `moment` writes a time (ms) as the clock on the wall showed it then.
pub fn laeufe_csv(world: &World, aufgabe: Aufgabe, koepfe: &Koepfe, moment: impl Fn(u64) -> String) -> String {
    let mut laeufe: Vec<(&Lauf, u64)> = ended(world, aufgabe).collect();
    laeufe.sort_by_key(|(l, _)| (l.started_at, &l.id));
    let zeile = |(lauf, end): (&Lauf, u64)| -> [String; SPALTEN] {
        let (time, vergessen) = (lauf.time(end), vergessen(lauf));
        let worked = |cell: String| if vergessen { String::new() } else { cell };
        let gebiet = world.gebiete.get(&lauf.blatt.gebiet).map_or("", |held| held.value.name.as_str());
        let gruppe = lauf.gruppe.as_ref().and_then(|id| world.gruppen.get(id)).map_or(koepfe.ohne_gruppe, |held| held.value.name.as_str());
        [
            text(gebiet),
            text(gruppe),
            text(&moment(lauf.started_at)),
            text(&moment(counts_until(lauf, end))),
            worked(minutes(time.ran)),
            worked(minutes(time.geschaetzt)),
            most_persons(lauf, end).to_string(),
            worked(format!("{:.2}", time.persons as f64 / HOUR_MS).replace('.', ",")),
            lauf.houses.to_string(),
            text(if vergessen { koepfe.vergessen } else { "" }),
        ]
    };
    let lines = std::iter::once(koepfe.spalten.map(text)).chain(laeufe.into_iter().map(zeile));
    lines.fold(String::from('\u{feff}'), |table, line| table + &line.join(";") + "\r\n")
}

fn minutes(ms: u64) -> String {
    (ms / 60_000).to_string()
}

/// A text as one cell. Somebody else chose the name of a Gebiet: one that begins like a formula gets an apostrophe, or the spreadsheet would run it.
fn text(text: &str) -> String {
    let formula = text.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let text = if formula { format!("'{text}") } else { text.to_string() };
    if text.contains([';', '"', '\n', '\r']) {
        return format!("\"{}\"", text.replace('"', "\"\""));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn a_cell_is_one_cell_and_never_a_formula() {
        assert_eq!(text("Nordstadt"), "Nordstadt");
        assert_eq!(text("Nord; \"Süd\""), "\"Nord; \"\"Süd\"\"\"");
        assert_eq!(text("=1+1"), "'=1+1");
        assert_eq!(text("@a;b"), "\"'@a;b\"");
        assert_eq!(text("Zeile\r\nzwei"), "\"Zeile\r\nzwei\"");
    }
}
