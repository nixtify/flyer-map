//! A building drawn as a relation: its outline from the outer ways, each a stretch of the wall in either direction, joined end to end, and
//! its courtyards from the inner ones.
use crate::{
    gather::{tag, valid},
    normalize::{Building, JsNum},
    plan::LngLat,
};
use std::collections::HashMap;

/// Twice the signed area of a closed ring, in square degrees: only to tell the larger ring from the smaller.
fn area(ring: &[LngLat]) -> f64 {
    let Some(&[x, y]) = ring.first() else { return 0.0 };
    ring.windows(2).map(|w| (w[0][0] - x) * (w[1][1] - y) - (w[1][0] - x) * (w[0][1] - y)).sum::<f64>().abs()
}

/// The closed rings the lines make, each with the line it is made of when that is only one. Lines meet where they share
/// a node, so their ends are equal to the last digit.
fn rings(lines: &[Vec<LngLat>]) -> Vec<(Vec<LngLat>, Option<usize>)> {
    let mut open: Vec<(usize, &[LngLat])> = lines.iter().map(Vec::as_slice).enumerate().filter(|(_, l)| l.len() >= 2).collect();
    let mut rings = Vec::new();
    while !open.is_empty() {
        let (first, line) = open.remove(0);
        let (mut ring, mut only) = (line.to_vec(), Some(first));
        while ring.first() != ring.last() {
            let end = ring[ring.len() - 1];
            let Some(next) = open.iter().position(|(_, l)| l.first() == Some(&end) || l.last() == Some(&end)) else { break };
            let (_, line) = open.remove(next);
            only = None;
            if line.first() == Some(&end) {
                ring.extend(&line[1..]);
            } else {
                ring.extend(line.iter().rev().skip(1));
            }
        }
        if ring.len() >= 4 && ring.first() == ring.last() {
            rings.push((ring, only));
        }
    }
    rings
}

/// The largest ring stands for a building of several parts. `None` when none closes.
fn outline(lines: &[Vec<LngLat>]) -> Option<(Vec<LngLat>, Option<usize>)> {
    rings(lines).into_iter().reduce(|best, ring| if area(&ring.0) > area(&best.0) { ring } else { best })
}

pub(crate) struct Relation {
    building: Building,
    /// The way that is its whole outline, when it is one.
    way: Option<f64>,
}

/// Is a relation with these tags the outline of a building? The rule of the Overpass query (`plan`), for sources that hand out every relation.
/// `type=building` is another thing: it gathers the parts of a building that is drawn already.
pub fn is_building<'a>(tags: impl IntoIterator<Item = (&'a str, &'a str)>) -> bool {
    let (mut multipolygon, mut building) = (false, false);
    for (key, value) in tags {
        multipolygon |= key == "type" && value == "multipolygon";
        building |= key == "building" && !value.is_empty();
    }
    multipolygon && building
}

/// A way of a relation: its line, and whether it goes around a hole.
pub struct Member {
    pub way: f64,
    pub inner: bool,
    pub line: Vec<LngLat>,
}

impl Relation {
    /// `None` when its outer ways enclose nothing.
    pub fn of(id: f64, tags: Vec<(String, String)>, members: Vec<Member>) -> Option<Relation> {
        let (courts, outer): (Vec<Member>, Vec<Member>) = members.into_iter().filter(|m| m.line.iter().all(|p| valid(*p))).partition(|m| m.inner);
        let lines = |of: Vec<Member>| of.into_iter().map(|m| m.line).collect::<Vec<_>>();
        let ids: Vec<f64> = outer.iter().map(|m| m.way).collect();
        let (ring, only) = outline(&lines(outer))?;
        let holes = rings(&lines(courts)).into_iter().map(|(ring, _)| ring).collect();
        Some(Relation { building: Building { id: JsNum(id), tags, ring, holes, relation: true }, way: only.map(|i| ids[i]) })
    }
}

/// Add the relations to the buildings drawn as one way each. Where the way that is the whole outline is a building itself, that one stands
/// for both (one house, one key) and takes over what only the relation says: its address, what kind of building it is, its courtyards.
/// How many went that way.
pub(crate) fn add(relations: Vec<Relation>, buildings: &mut Vec<Building>) -> usize {
    let known: HashMap<u64, usize> = buildings.iter().enumerate().map(|(i, b)| (b.id.0.to_bits(), i)).collect();
    let mut merged = 0;
    for Relation { building: relation, way } in relations {
        let Some(&at) = way.and_then(|id| known.get(&id.to_bits())) else {
            buildings.push(relation);
            continue;
        };
        merged += 1;
        let building = &mut buildings[at];
        building.holes = relation.holes;
        // an address whole or not at all: a number of the one on a street of the other would be an address nobody has
        let address = tag(&relation.tags, "addr:housenumber").is_some() && tag(&building.tags, "addr:housenumber").is_none();
        let kind = tag(&building.tags, "building") == Some("yes");
        let taken = |key: &str| (address && key.starts_with("addr:")) || (kind && key == "building");
        building.tags.retain(|(k, _)| !taken(k));
        building.tags.extend(relation.tags.into_iter().filter(|(k, _)| taken(k)));
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(lines: &[Vec<LngLat>]) -> Option<Vec<LngLat>> {
        super::outline(lines).map(|(ring, _)| ring)
    }

    const A: LngLat = [0.0, 0.0];
    const B: LngLat = [2.0, 0.0];
    const C: LngLat = [2.0, 2.0];
    const D: LngLat = [0.0, 2.0];

    #[test]
    fn stretches_in_any_order_and_direction_make_one_ring() {
        assert_eq!(outline(&[vec![A, B], vec![A, D, C], vec![B, C]]), Some(vec![A, B, C, D, A]));
        assert_eq!(outline(&[vec![A, B, C, A]]), Some(vec![A, B, C, A]), "one closed way is the ring");
    }

    #[test]
    fn of_several_parts_the_largest_stands_for_the_building() {
        let small = vec![[5.0, 5.0], [5.5, 5.0], [5.5, 5.5], [5.0, 5.0]];
        assert_eq!(outline(&[small.clone(), vec![A, B, C, D, A]]), Some(vec![A, B, C, D, A]));
        assert_eq!(outline(&[vec![A, B, C, D, A], small]), Some(vec![A, B, C, D, A]));
    }

    #[test]
    fn what_does_not_close_is_no_outline() {
        assert_eq!(outline(&[vec![A, B], vec![C, D]]), None);
        assert_eq!(outline(&[]), None);
        assert_eq!(outline(&[vec![A, B], vec![B, A]]), None, "there and back encloses nothing");
    }
}
