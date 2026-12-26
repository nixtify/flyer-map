//! The field: the houses and street pieces of a place, as the map derivation gives them (ARCHITEKTUR.md §5), and what the marking tools ask of
//! them. Nothing here knows of statuses, rights or the screen: a tool asks "which houses", the device decides what happens to them.
pub mod geo;
mod index;
mod route;

pub use geo::{LngLat, Metres};
pub use index::{bare, Index};

use fm_domain::{
    map::{MapPins, Pin},
    Key,
};
use serde::{Deserialize, Serialize};

/// A piece of a street between two crossings (or a path houses stand on).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Street {
    pub key: Key,
    pub name: String,
    pub line: Vec<LngLat>,
    /// A footway or track: drawn dashed.
    #[serde(default)]
    pub path: bool,
}

impl Street {
    /// The street between two crossings this piece is part of, and where in it: the street engine cuts each such street into pieces of
    /// about ten metres and names them `<street>~<n>` (a street short enough for one piece keeps its own name, `n` 0).
    pub fn group(&self) -> (&str, u32) {
        let key = self.key.as_str();
        match key.rsplit_once('~') {
            Some((street, n)) => n.parse().map_or((key, 0), |n| (street, n)),
            None => (key, 0),
        }
    }
}

/// A further address of a house: a number, and the street when it is not the one the house stands on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Address {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street: Option<String>,
    pub number: String,
}

/// So many further addresses of a house are written out: a block of flats can have dozens, and an address stands on one line.
const MORE_SHOWN: usize = 3;

/// A house with an address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct House {
    pub key: Key,
    /// Where it is counted and tapped.
    pub at: LngLat,
    /// Its outline, closed (the first point again at the end).
    pub ring: Vec<LngLat>,
    /// Its courtyards, closed rings inside `ring`: open ground, or room for another house.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<LngLat>>,
    /// The street piece it belongs to: an index into [`Field::streets`]. Real map data has houses no street is near enough to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub street: Option<u32>,
    pub number: String,
    /// The street its address names, when that is not the name of its piece (a house on a path, an address node).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addr: Option<String>,
    /// Further addresses in the same building. It is still one house: one key, one mark, counted once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<Address>,
}

impl House {
    /// Does `p` lie in the building, not beside it and not in a courtyard?
    pub fn covers(&self, p: LngLat) -> bool {
        geo::contains(&self.ring, p) && !self.holes.iter().any(|hole| geo::contains(hole, p))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub streets: Vec<Street>,
    pub houses: Vec<House>,
}

impl Field {
    /// The part of the field that belongs to a Gebiet: the houses that stand inside `ring`, the street pieces they stand on, and the
    /// pieces whose middle lies inside it (a crossing has no houses, and a Strecke runs over it: without them the way breaks at every
    /// corner; v5 kept them too).
    pub fn within(&self, ring: &[LngLat]) -> Field {
        let mut kept = vec![u32::MAX; self.streets.len()];
        let mut out = Field::default();
        let bounds = geo::Bounds::of(ring);
        for house in self.houses.iter().filter(|h| bounds.has(h.at) && geo::contains(ring, h.at)) {
            let street = house.street.filter(|s| (*s as usize) < self.streets.len()).map(|s| {
                let slot = &mut kept[s as usize];
                if *slot == u32::MAX {
                    *slot = out.streets.len() as u32;
                    out.streets.push(self.streets[s as usize].clone());
                }
                *slot
            });
            out.houses.push(House { street, ..house.clone() });
        }
        for (s, street) in self.streets.iter().enumerate() {
            if kept[s] != u32::MAX {
                continue;
            }
            let (Some(a), Some(b)) = (street.line.first(), street.line.last()) else { continue };
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            if bounds.has(middle) && geo::contains(ring, middle) {
                kept[s] = out.streets.len() as u32;
                out.streets.push(street.clone());
            }
        }
        out
    }

    /// How long the streets are together, in metres; footways and tracks are none. A piece outside the outline is in
    /// the field of a Gebiet when one of its houses stands on it, so a street on the border may count for both sides.
    pub fn streets_m(&self) -> u32 {
        let length = |line: &[LngLat]| {
            let Some(frame) = line.first().map(|at| geo::Frame::at(*at)) else { return 0.0 };
            line.windows(2).map(|w| (frame.xy(w[0]), frame.xy(w[1]))).map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])).sum::<f64>()
        };
        self.streets.iter().filter(|s| !s.path).map(|s| length(&s.line)).sum::<f64>().round() as u32
    }

    /// What is pinned to a Gebiet whose ground this is: the pieces it was put together from, and what was counted in it.
    pub fn pinned(&self, pins: Vec<Pin>, engine: String) -> MapPins {
        MapPins { pins, engine, houses: self.houses.len() as u32, streets_m: Some(self.streets_m()) }
    }

    /// The street of a house: the one its address names, else its piece's; empty when neither has a name.
    pub fn street_of<'a>(&'a self, house: &'a House) -> &'a str {
        house.addr.as_deref().or_else(|| house.street.and_then(|s| self.streets.get(s as usize)).map(|s| s.name.as_str())).unwrap_or("")
    }

    /// The address of a house: street name and number, then the first of its further ones ("Marktstraße 5, 5a, Am Wall 2, …").
    pub fn address(&self, house: &House) -> String {
        let street = self.street_of(house);
        let mut text = [street, &house.number].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        for a in house.more.iter().take(MORE_SHOWN) {
            if !text.is_empty() {
                text.push_str(", ");
            }
            if let Some(other) = &a.street {
                text.push_str(other);
                text.push(' ');
            }
            text.push_str(&a.number);
        }
        if house.more.len() > MORE_SHOWN {
            text.push_str(", …");
        }
        if text.is_empty() {
            "Haus ohne Adresse".to_string()
        } else {
            text
        }
    }
}
