//! A Lauf as its page shows it (FEATURES.md P6): who set how many houses in it. A mark says itself which Lauf it was made in; it counts for whoever
//! set it last.
use fm_domain::{EntityKind, LaufId, Sheet, Status};

/// Per person (as the log names them, `by`): houses set in the Lauf, most first, then by name. A house that is open again was put right in a
/// Sonderänderung (`sonder`) and is nothing done in a Lauf.
pub fn who_did(sheet: &Sheet, lauf: &LaufId, sonder: bool) -> Vec<(String, u32)> {
    let mut by: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
    let counts = |status| sonder || status != Status::Open;
    for (_, mark) in sheet.live_marks().filter(|(key, m)| m.lauf.as_ref() == Some(lauf) && counts(m.status) && key.kind() == Some(EntityKind::House)) {
        *by.entry(mark.by.as_str()).or_default() += 1;
    }
    let mut v: Vec<(String, u32)> = by.into_iter().map(|(p, n)| (p.to_string(), n)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// "1 h 05 min", "12 min".
pub fn duration(ms: u64) -> String {
    let min = ms / 60_000;
    match (min / 60, min % 60) {
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m:02} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_domain::{Key, Mark, OpId};

    #[test]
    fn who_set_how_many_houses_in_the_lauf() {
        let mut s = Sheet::default();
        let mut mark = |key: Key, status: Status, by: &str, lauf: Option<&str>, removed: bool| {
            s.marks.insert(key, Mark { status, op: OpId::new("x"), by: by.into(), lauf: lauf.map(LaufId::new), removed });
        };
        mark(Key::house("1"), Status::Completed, "anna", Some("l"), false);
        mark(Key::house("2"), Status::Later, "anna", Some("l"), false);
        mark(Key::house("3"), Status::Completed, "ben", Some("l"), false);
        mark(Key::house("8"), Status::NotDeliverable, "aaron", Some("l"), false);
        // in another Lauf or none, a street, a house set back to open, one cleaned away: none of them count
        mark(Key::house("4"), Status::Completed, "ben", Some("other"), false);
        mark(Key::house("5"), Status::Completed, "ben", None, false);
        mark(Key::segment("s"), Status::Completed, "ben", Some("l"), false);
        mark(Key::house("6"), Status::Open, "ben", Some("l"), false);
        mark(Key::house("7"), Status::Completed, "ben", Some("l"), true);
        // most first; the same number by name
        let l = LaufId::new("l");
        assert_eq!(who_did(&s, &l, false), [("anna".to_string(), 2), ("aaron".to_string(), 1), ("ben".to_string(), 1)]);
        assert_eq!(who_did(&s, &l, true), [("anna".to_string(), 2), ("ben".to_string(), 2), ("aaron".to_string(), 1)], "to open one again is what it was for");
    }

    #[test]
    fn how_long() {
        assert_eq!(duration(12 * 60_000 + 59_999), "12 min");
        assert_eq!(duration(65 * 60_000), "1 h 05 min");
    }
}
