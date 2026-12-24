//! Keys as numbers. The engine names a street piece `s<way>:<node>`, `#<n>` when the way meets that node again, `~<part>` when the street
//! is cut into parts; and a house by a letter and the number of what it is in OpenStreetMap. A key is taken apart only when putting it
//! together again gives the very same text.

/// The street a piece is cut from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stem {
    pub way: i64,
    pub node: i64,
    /// 0: not named.
    pub again: u64,
}

impl Stem {
    pub fn parse(text: &str) -> Option<Stem> {
        let (way, rest) = text.strip_prefix('s')?.split_once(':')?;
        let (node, again) = rest.split_once('#').unwrap_or((rest, "0"));
        let stem = Stem { way: way.parse().ok()?, node: node.parse().ok()?, again: again.parse().ok()? };
        (stem.text() == text).then_some(stem)
    }
    pub fn text(&self) -> String {
        let Stem { way, node, again } = self;
        if *again == 0 {
            format!("s{way}:{node}")
        } else {
            format!("s{way}:{node}#{again}")
        }
    }
}

/// The street and the part, when the id names one.
pub fn part_of(id: &str) -> (&str, Option<u64>) {
    id.rsplit_once('~')
        .and_then(|(stem, part)| Some((stem, part.parse::<u64>().ok().filter(|p| p.to_string() == part)?)))
        .map_or((id, None), |(s, p)| (s, Some(p)))
}

/// The letters of the houses, by their place.
const HOUSES: [&str; 3] = ["h", "a", "r"];

/// The kind and the number of a house.
pub fn house_of(id: &str) -> Option<(u64, i64)> {
    let kind = HOUSES.iter().position(|k| id.starts_with(k))? as u64;
    let number: i64 = id[1..].parse().ok()?;
    (house_text(kind, number)? == id).then_some((kind, number))
}
pub fn house_text(kind: u64, number: i64) -> Option<String> {
    Some(format!("{}{number}", HOUSES.get(usize::try_from(kind).ok()?)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_comes_back_the_same_is_a_number() {
        assert_eq!(Stem::parse("s12:34"), Some(Stem { way: 12, node: 34, again: 0 }));
        assert_eq!(Stem::parse("s-12:34#2"), Some(Stem { way: -12, node: 34, again: 2 }));
        for not in ["s12", "s012:34", "s+1:2", "s1:13.0,51.2", "s1:2#0", "s1:2#", "x1:2", "s1:2#x", ""] {
            assert_eq!(Stem::parse(not), None, "{not}");
        }
        assert_eq!(part_of("s1:2#3~4"), ("s1:2#3", Some(4)));
        assert_eq!(part_of("s1:2~04"), ("s1:2~04", None));
        assert_eq!(part_of("s1:2"), ("s1:2", None));
        assert_eq!((house_of("h5"), house_of("a5"), house_of("r-5")), (Some((0, 5)), Some((1, 5)), Some((2, -5))));
        assert_eq!((house_of("h05"), house_of("w5"), house_of("h"), house_of("ä5"), house_of("")), (None, None, None, None, None));
    }
}
