//! Which colour each Lauf of a Gebiet has, in the timeline and on the map: the points say what the colours of the houses mean. A Lauf keeps its colour
//! when a later one is added. More than [`FARBEN`] nobody tells apart at a glance: then the latest have one, and what was before shares [`NEUTRAL`].
use fm_bilanz::Reihe;
use fm_domain::{BlattId, Key, LaufId, Sheet};

pub const FARBEN: usize = 6;
/// What was settled in no Lauf, or in one of long ago.
pub const NEUTRAL: u8 = 0;

/// What the map is to show in the colours of its Läufe.
#[derive(Clone, Debug, PartialEq)]
pub struct Gefaerbt {
    pub blatt: BlattId,
    /// Only the houses of this one have its colour.
    pub nur: Option<LaufId>,
}

/// The colour of the Lauf at `place` (0 is the oldest) of `all`: [`NEUTRAL`], or 1 to [`FARBEN`].
pub fn farbe(place: usize, all: usize) -> u8 {
    if place + FARBEN < all {
        NEUTRAL
    } else {
        (place % FARBEN) as u8 + 1
    }
}

/// The colour of a house or a street piece; `None`: nothing is settled there, or not by the Lauf asked for.
pub fn farbe_of(reihe: &Reihe, sheet: &Sheet, key: &Key, nur: Option<&LaufId>) -> Option<u8> {
    let place = reihe.settled_by(sheet.marks.get(key))?;
    let asked = nur.is_none_or(|nur| place.is_some_and(|p| reihe.laeufe[p].id == *nur));
    asked.then(|| place.map_or(NEUTRAL, |p| farbe(p, reihe.laeufe.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_have_a_colour_each_and_keep_it() {
        let of = |all: usize| (0..all).map(|i| farbe(i, all)).collect::<Vec<_>>();
        assert_eq!(of(3), [1, 2, 3]);
        assert_eq!(of(6), [1, 2, 3, 4, 5, 6]);
        assert_eq!(of(8), [NEUTRAL, NEUTRAL, 3, 4, 5, 6, 1, 2]);
        for all in 1..40 {
            let (now, then) = (of(all), of(all + 1));
            assert!(now.iter().zip(&then).all(|(a, b)| a == b || *b == NEUTRAL), "another Lauf repaints none, at {all}");
            let mut own: Vec<u8> = now.into_iter().filter(|f| *f != NEUTRAL).collect();
            own.sort_unstable();
            own.dedup();
            assert_eq!(own.len(), all.min(FARBEN), "no colour twice, at {all}");
        }
    }
}
