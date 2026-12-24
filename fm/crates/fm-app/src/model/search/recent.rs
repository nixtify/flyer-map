//! What was opened last, for the search before anything is typed. Only what tells the things apart is kept (their ids), never a name: what is
//! gone, or not the person's to see any more, has no name to show and stays away.
use super::Target;

/// How many are kept and shown.
pub const MOST: usize = 4;

/// What was kept, the latest first. Anything unreadable is nothing.
pub fn read(kept: &str) -> Vec<Target> {
    let mut all: Vec<Target> = serde_json::from_str(kept).unwrap_or_default();
    all.truncate(MOST);
    all
}

/// The text to keep once `now` was opened.
pub fn opened(kept: &str, now: Target) -> String {
    let mut all = read(kept);
    all.retain(|t| *t != now);
    all.insert(0, now);
    all.truncate(MOST);
    serde_json::to_string(&all).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_domain::{GebietId, Key};

    #[test]
    fn the_latest_four_stand_once_each() {
        let g = |id: &str| Target::Gebiet(GebietId::new(id));
        let mut kept = String::new();
        for id in ["a", "b", "c", "d", "e", "c"] {
            kept = opened(&kept, g(id));
        }
        assert_eq!(read(&kept), vec![g("c"), g("e"), g("d"), g("b")]);
        kept = opened(&kept, Target::House(GebietId::new("a"), Key::house("7")));
        assert_eq!(read(&kept)[0], Target::House(GebietId::new("a"), Key::house("7")));
        assert_eq!(read(&kept).len(), MOST);
    }

    #[test]
    fn what_cannot_be_read_is_nothing() {
        assert!(read("").is_empty());
        assert!(read("{\"alt\":1}").is_empty());
    }
}
