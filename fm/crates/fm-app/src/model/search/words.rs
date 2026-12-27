//! How the words people type are compared with the words of the app: upper and lower case are the same, ü is u and also ue, ß is ss, and one
//! slip of the finger is forgiven.

/// Lower case, umlauts as their vowel, ß as ss, everything else that is not a letter or a digit a space.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => out.push('a'),
            'ö' => out.push('o'),
            'ü' => out.push('u'),
            'ß' => out.push_str("ss"),
            'é' | 'è' | 'ê' => out.push('e'),
            c if c.is_alphanumeric() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

/// `ae`, `oe` and `ue` as the vowel of the umlaut they stand for.
fn joined(folded: &str) -> String {
    folded.replace("ae", "a").replace("oe", "o").replace("ue", "u")
}

/// A folded word, ready to be compared. It is kept with `ue` as `u`, so that "muhlen" finds the "Muehlenweg", and as it stands, so that
/// "erweg" still finds the "Mauerweg".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub plain: String,
    joined: Option<String>,
}

/// How well a typed word fits a word of the app, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    Whole,
    Start,
    Inside,
    Slip,
    None,
}

impl Word {
    /// `folded` is one word as [`fold`] gives it.
    pub fn new(folded: &str) -> Word {
        let joined = joined(folded);
        Word { joined: (joined != folded).then_some(joined), plain: folded.to_string() }
    }

    fn joined(&self) -> &str {
        self.joined.as_deref().unwrap_or(&self.plain)
    }

    pub fn is_number(&self) -> bool {
        self.plain.starts_with(|c: char| c.is_ascii_digit())
    }

    /// How well this typed word fits `word`.
    pub fn fit(&self, word: &Word) -> Fit {
        let either = |fits: fn(&str, &str) -> bool| fits(&self.plain, &word.plain) || fits(self.joined(), word.joined());
        if either(|q, w| q == w) {
            Fit::Whole
        } else if either(|q, w| w.starts_with(q)) {
            Fit::Start
        } else if self.plain.len() >= 3 && either(|q, w| w.contains(q)) {
            Fit::Inside
        } else if !self.is_number() && self.plain.chars().count() >= 4 && either(starts_with_a_slip) {
            // (a number that is nearly right is another house)
            Fit::Slip
        } else {
            Fit::None
        }
    }
}

/// `word` starts with `typed` but for one letter added, dropped or changed, or two neighbours swapped.
fn starts_with_a_slip(typed: &str, word: &str) -> bool {
    let (mut q, mut w) = (typed.chars(), word.chars());
    loop {
        let (q0, w0) = (q.clone(), w.clone());
        let (a, b) = (q.next(), w.next());
        if a.is_some() && a == b {
            continue;
        }
        let starts = |mut word: std::str::Chars, typed: std::str::Chars| typed.into_iter().all(|c| word.next() == Some(c));
        let Some(a) = a else { return true };
        // `q` and `w` stand behind the letter that differs, `q0` and `w0` before it
        let added = starts(w0, q.clone());
        let changed = b.is_some() && starts(w.clone(), q.clone());
        let dropped = b.is_some() && starts(w.clone(), q0);
        let swapped = q.next() == b && b.is_some() && w.next() == Some(a) && starts(w, q);
        return added || changed || dropped || swapped;
    }
}

/// The words of a text.
pub fn words(text: &str) -> Vec<Word> {
    fold(text).split_whitespace().map(Word::new).collect()
}

/// How well the text answers the query: as well as the word of the query that fits worst.
pub fn strength(text: &str, query: &str) -> Fit {
    let have = words(text);
    let best = |q: Word| have.iter().map(|w| q.fit(w)).min().unwrap_or(Fit::None);
    words(query).into_iter().map(best).max().unwrap_or(Fit::Whole)
}

/// The query fits the text the way the search finds things: every word of the query fits some word of the text. A list filtered by a field
/// (FEATURES.md U11) keeps what fits; an empty query keeps everything.
pub fn fits(text: &str, query: &str) -> bool {
    strength(text, query) != Fit::None
}

/// Text in the order people expect: numbers by their value, so "Weg 2" comes before "Weg 10".
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = 0u64;
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        n = n.saturating_mul(10).saturating_add(u64::from(c as u8 - b'0'));
                        it.next();
                    }
                    n
                };
                let (m, n) = (take(&mut x), take(&mut y));
                if m != n {
                    return m.cmp(&n);
                }
            }
            (Some(c), Some(d)) => {
                if c != d {
                    return c.cmp(&d);
                }
                x.next();
                y.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(typed: &str, word: &str) -> Fit {
        words(typed)[0].fit(&words(word)[0])
    }

    #[test]
    fn umlauts_and_case_do_not_matter() {
        assert_eq!(fold("Straße Nr.3"), "strasse nr 3");
        for typed in ["Mühlenweg", "muehlenweg", "muhlenweg", "MÜHLENWEG"] {
            for word in ["Mühlenweg", "Muehlenweg", "Muhlenweg"] {
                assert_eq!(fit(typed, word), Fit::Whole, "{typed} is {word}");
            }
        }
        assert_eq!(fit("strasse", "Straße"), Fit::Whole);
        // the ue of a word without an umlaut is still two letters
        assert_eq!(fit("erweg", "Mauerweg"), Fit::Inside);
    }

    #[test]
    fn one_slip_is_forgiven_but_not_two() {
        assert_eq!(fit("nrodstadt", "Nordstadt"), Fit::Slip, "two letters swapped");
        assert_eq!(fit("nordstat", "Nordstadt"), Fit::Slip, "a letter missing");
        assert_eq!(fit("norddst", "Nordstadt"), Fit::Slip, "a letter too many");
        assert_eq!(fit("nordstadtt", "Nordstadt"), Fit::Slip, "a letter too many at the end");
        assert_eq!(fit("nardst", "Nordstadt"), Fit::Slip, "another letter");
        assert_eq!(fit("sudvirtel", "Südviertel"), Fit::Slip);
        assert_eq!(fit("nrdstat", "Nordstadt"), Fit::None, "two slips");
        assert_eq!(fit("nor", "Nxrd"), Fit::None, "too short to tell a slip from another word");
        assert_eq!(fit("1234", "1235"), Fit::None, "a number that is nearly right is another house");
    }

    #[test]
    fn house_numbers_come_in_their_order() {
        use std::cmp::Ordering::*;
        assert_eq!(natural("Weg 2", "Weg 10"), Less);
        assert_eq!(natural("Weg 10", "Weg 10"), Equal);
        assert_eq!(natural("Weg 10a", "Weg 10"), Greater);
        assert_eq!(natural("Am Hang", "Weg 1"), Less);
    }

    #[test]
    fn a_list_keeps_what_fits_its_filter() {
        assert!(fits("Gruppe Nord · Nordstadt", ""), "an empty filter keeps everything");
        assert!(fits("Gruppe Nord · Nordstadt", "nord"));
        assert!(fits("Gruppe Süd · Südviertel", "sud vier"), "every word, umlauts folded");
        assert!(fits("Anna Schmidt", "schmitd"), "one slip");
        assert!(!fits("Anna Schmidt", "anna meier"), "every word must fit");
        assert!(!fits("Nordstadt", "süd"));
    }
}
