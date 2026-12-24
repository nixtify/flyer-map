//! The elements of OpenStreetMap, one by one, into what the street engine reads. It does not matter where they come from: an Overpass answer
//! (`normalize`) or an extract of a whole city. What cannot be used is counted, never silently kept.
use crate::{
    normalize::{Address, Building, JsNum, PackStats, RawOsm, Way},
    plan::LngLat,
    relation::{self, Member, Relation},
};
use serde_json::Value;
use std::collections::HashMap;

/// The longest value of a tag, in UTF-16 units.
const MAX_TAG: usize = 200;

type Tags = Vec<(String, String)>;

/// Cut to [`MAX_TAG`], between two characters.
fn cut(mut tags: Tags) -> Tags {
    for (_, value) in &mut tags {
        let mut units = 0;
        if let Some((end, _)) = value.char_indices().find(|(_, c)| {
            units += c.len_utf16();
            units > MAX_TAG
        }) {
            value.truncate(end);
        }
    }
    tags
}

pub(crate) fn valid(p: LngLat) -> bool {
    p[0].is_finite() && p[1].is_finite() && p[0].abs() <= 180.0 && p[1].abs() <= 85.0
}

pub(crate) fn tag<'a>(tags: &'a [(String, String)], key: &str) -> Option<&'a str> {
    tags.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
}

/// Insertion-ordered map by OSM id: a later element with the same id replaces the value and keeps the place (like a JavaScript `Map`).
struct ById<T> {
    items: Vec<T>,
    index: HashMap<u64, usize>,
}

impl<T> Default for ById<T> {
    fn default() -> Self {
        ById { items: Vec::new(), index: HashMap::new() }
    }
}

impl<T> ById<T> {
    fn set(&mut self, id: f64, item: T) {
        let key = if id == 0.0 { 0 } else { id.to_bits() };
        match self.index.get(&key) {
            Some(&i) => self.items[i] = item,
            None => {
                self.index.insert(key, self.items.len());
                self.items.push(item);
            }
        }
    }
}

#[derive(Default)]
pub struct Gather {
    ways: ById<Way>,
    buildings: ById<Building>,
    addresses: ById<Address>,
    relations: ById<Relation>,
    dropped: Vec<(&'static str, usize)>,
}

impl Gather {
    /// Count an element that is of no use, by the reason.
    pub fn drop(&mut self, reason: &'static str) {
        match self.dropped.iter_mut().find(|(r, _)| *r == reason) {
            Some(entry) => entry.1 += 1,
            None => self.dropped.push((reason, 1)),
        }
    }

    /// A point; only one with a house number counts.
    pub fn node(&mut self, id: f64, tags: Tags, point: LngLat) {
        if tag(&tags, "addr:housenumber").is_none() {
            return;
        }
        if !valid(point) {
            return self.drop("node_bad_coordinate");
        }
        self.addresses.set(id, Address { id: JsNum(id), tags: cut(tags), point });
    }

    /// A road or a building. `nodes`: the ids of its points, when there is one for each.
    pub fn way(&mut self, id: f64, tags: Tags, coords: Vec<LngLat>, nodes: Option<Value>) {
        if coords.len() < 2 || !coords.iter().all(|p| valid(*p)) {
            return self.drop("way_bad_geometry");
        }
        if tag(&tags, "highway").is_some() {
            self.ways.set(id, Way { id: JsNum(id), tags: cut(tags), coords, nodes });
        } else if tag(&tags, "building").is_some() {
            if coords.len() < 4 || coords.first() != coords.last() {
                return self.drop("building_ring_open");
            }
            self.buildings.set(id, Building { id: JsNum(id), tags: cut(tags), ring: coords, holes: Vec::new(), relation: false });
        }
    }

    /// Only the outline of a building counts.
    pub fn relation(&mut self, id: f64, tags: Tags, members: Vec<Member>) {
        if !relation::is_building(tags.iter().map(|(k, v)| (k.as_str(), v.as_str()))) {
            return;
        }
        match Relation::of(id, cut(tags), members) {
            Some(relation) => self.relations.set(id, relation),
            None => self.drop("relation_no_outline"),
        }
    }

    pub fn finish(mut self) -> (RawOsm, PackStats) {
        let mut buildings = std::mem::take(&mut self.buildings.items);
        for _ in 0..relation::add(std::mem::take(&mut self.relations.items), &mut buildings) {
            self.drop("relation_way_is_building");
        }
        let raw = RawOsm { ways: self.ways.items, buildings, addresses: self.addresses.items };
        let stats = PackStats { elements: 0, ways: raw.ways.len(), buildings: raw.buildings.len(), addresses: raw.addresses.len(), dropped: self.dropped };
        (raw, stats)
    }
}
