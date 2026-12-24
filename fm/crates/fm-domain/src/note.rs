//! Field notes: a quick flag and/or a short text on a street, a house or a whole Gebiet. The note itself is `model::Notiz`; here are its flag, the
//! keys a note may hang on and the one rule for its text.
use crate::answer::Reason;
use serde::{Deserialize, Serialize};

pub const NOTE_TEXT_MAX: usize = 500;
pub const PIN_TITLE_MAX: usize = 160;

/// A Sondermarker (FEATURES.md P8): something about a house, a street piece, a point or a whole Gebiet that somebody has to see to. It is open until
/// somebody has. It rides on a note, whose text says more, and never counts as progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    #[serde(default)]
    pub art: PinArt,
    /// A name of its own. Those of before kinds have one, a new one needs none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Where in the Gebiet, for one that is on the Gebiet and on no house.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub punkt: Option<Punkt>,
    pub status: PinStatus,
}

/// What a Sondermarker is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PinArt {
    /// Somebody was there and left it out.
    Vergessen,
    /// Nobody was there yet, and somebody asks.
    NichtAbgeholt,
    /// Anything else: its text says what.
    #[default]
    Besonderheit,
}

impl PinArt {
    pub const ALL: [PinArt; 3] = [PinArt::Vergessen, PinArt::NichtAbgeholt, PinArt::Besonderheit];
}

/// Has somebody seen to it? (The four of before are read as these two.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PinStatus {
    #[serde(alias = "needs-follow-up")]
    Open,
    #[serde(alias = "collected", alias = "unavailable")]
    Done,
}

impl PinStatus {
    pub const ALL: [PinStatus; 2] = [PinStatus::Open, PinStatus::Done];
}

/// A place on the map, in millionths of a degree (a tenth of a metre): the same number on every device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Punkt(i32, i32);

impl Punkt {
    pub fn new([lng, lat]: [f64; 2]) -> Punkt {
        Punkt((lng * 1e6).round() as i32, (lat * 1e6).round() as i32)
    }
    pub fn at(self) -> [f64; 2] {
        [f64::from(self.0) / 1e6, f64::from(self.1) / 1e6]
    }
}

/// The Sondermarker with its name cleaned as every text is, on a note with this key and (cleaned) text; or what is wrong with it. A point is a place in
/// a Gebiet, and what is neither forgotten nor asked for has to be said in words.
pub fn clean_pin(pin: &Pin, key: &str, text: &str) -> Result<Pin, Reason> {
    let title = clean(&pin.title, PIN_TITLE_MAX);
    if pin.punkt.is_some() && !key.starts_with("a:") {
        return Err(Reason::BadKey);
    }
    if pin.art == PinArt::Besonderheit && title.is_empty() && text.is_empty() {
        return Err(Reason::BadText);
    }
    Ok(Pin { title, ..pin.clone() })
}

/// What a flag says in one tap. `Dog` and `Danger` are no longer offered but may sit in older notes: they are still read, shown and synced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flag {
    Locked,
    Nope,
    Full,
    Again,
    Info,
    Dog,
    Danger,
}

impl Flag {
    /// The order of the picker; legacy flags last.
    pub const ALL: [Flag; 7] = [Flag::Locked, Flag::Nope, Flag::Full, Flag::Again, Flag::Info, Flag::Dog, Flag::Danger];
    pub const OFFERED: [Flag; 5] = [Flag::Locked, Flag::Nope, Flag::Full, Flag::Again, Flag::Info];

    pub fn as_str(self) -> &'static str {
        match self {
            Flag::Locked => "locked",
            Flag::Nope => "nope",
            Flag::Full => "full",
            Flag::Again => "again",
            Flag::Info => "info",
            Flag::Dog => "dog",
            Flag::Danger => "danger",
        }
    }
    pub fn parse(text: &str) -> Option<Flag> {
        Flag::ALL.into_iter().find(|f| f.as_str() == text)
    }
    pub fn label(self) -> &'static str {
        match self {
            Flag::Dog => "Hund",
            Flag::Locked => "Kein Zutritt",
            Flag::Nope => "Keine Werbung",
            Flag::Full => "Briefkasten voll",
            Flag::Again => "Nochmal kommen",
            Flag::Danger => "Gefahr",
            Flag::Info => "Hinweis",
        }
    }
}

/// `s:`/`h:` for a street piece or a house, `a:<areaId>` for a whole Gebiet; 1 to 80 characters of `A-Za-z0-9#:._~@-` after the prefix.
pub fn is_note_key(key: &str) -> bool {
    let Some((prefix, id)) = key.split_at_checked(2) else { return false };
    matches!(prefix, "s:" | "h:" | "a:") && (1..=80).contains(&id.chars().count()) && id.chars().all(|c| c.is_ascii_alphanumeric() || "#:._~@-".contains(c))
}

fn is_control(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}')
}

/// Control characters out, whitespace trimmed, length capped (in UTF-16 units, as JavaScript counts): the same rule on device and server.
pub fn clean_text(value: &str) -> String {
    clean(value, NOTE_TEXT_MAX)
}

fn clean(value: &str, max: usize) -> String {
    let kept: String = value.chars().filter(|c| !is_control(*c)).collect();
    let trimmed = kept.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}');
    let mut units = 0;
    trimmed
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= max
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_flags_and_text() {
        assert!(is_note_key("a:area_n") && is_note_key("s:12~3") && is_note_key("h:w9"));
        assert!(!is_note_key("x:1") && !is_note_key("a:") && !is_note_key("a"));
        assert_eq!(Flag::parse("dog"), Some(Flag::Dog));
        assert_eq!(Flag::parse("cat"), None);
        assert_eq!(clean_text("  hi\u{0007}\tthere \n"), "hi\tthere");
        assert_eq!(clean_text(&"x".repeat(600)).len(), 500);
        assert_eq!(clean_text(&"😀".repeat(300)).chars().count(), 250, "an emoji is two units, as in JavaScript");
    }

    #[test]
    fn a_sondermarker_says_what_it_is_about() {
        let pin = |art, title: &str| Pin { art, title: title.into(), punkt: None, status: PinStatus::Open };
        assert_eq!(clean_pin(&pin(PinArt::Besonderheit, " \u{0007} "), "h:1", ""), Err(Reason::BadText));
        assert!(clean_pin(&pin(PinArt::Besonderheit, ""), "h:1", "Hinterhof").is_ok() && clean_pin(&pin(PinArt::Vergessen, ""), "a:g", "").is_ok());
        assert_eq!(clean_pin(&pin(PinArt::Vergessen, &"x".repeat(200)), "h:1", "").map(|p| p.title.len()), Ok(160));
        let there = Pin { punkt: Some(Punkt::new([9.123_456_7, 48.5])), ..pin(PinArt::Vergessen, "") };
        assert!(clean_pin(&there, "a:g", "").is_ok_and(|p| p.punkt.is_some_and(|p| p.at() == [9.123_457, 48.5])));
        assert_eq!(clean_pin(&there, "h:1", ""), Err(Reason::BadKey), "a house is a place already");
    }

    /// What was stored before there were kinds, word for word.
    #[test]
    fn the_sondermarker_of_before_are_read() {
        for (status, now) in [("open", PinStatus::Open), ("needs-follow-up", PinStatus::Open), ("collected", PinStatus::Done), ("unavailable", PinStatus::Done)]
        {
            let read: Pin = serde_json::from_str(&format!("{{\"title\":\"Altpapier\",\"status\":\"{status}\"}}")).unwrap();
            assert_eq!(read, Pin { art: PinArt::Besonderheit, title: "Altpapier".into(), punkt: None, status: now });
        }
    }
}
