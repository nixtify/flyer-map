//! A building drawn as a relation: its outline from the outer ways, each a stretch of the wall in either direction, joined end to end, and
//! its courtyards from the inner ones.
use crate::{
    normalize::{number, point_of, tag, valid, Building, JsNum},
    plan::LngLat,
};
use serde_json::Value;
use std::collections::HashMap;

/// Twice the signed area of a closed ring, in square degrees: only to tell the larger ring from the smaller.
fn area(ring: &[LngLat]) -> f64 {
    let Some(&[x, y]) = ring.first() else { return 0.0 };
    ring.windows(2).map(|w| (w[0][0] - x) * (w[1][1] - y) - (w[1][0] - x) * (w[0][1] - y)).sum::<f64>().abs()
}

/// The closed rings the lines make. Lines meet where they share a node, so their ends are equal to the last digit.
fn rings(lines: &[Vec<LngLat>]) -> Vec<Vec<LngLat>> {
    let mut open: Vec<&[LngLat]> = lines.iter().map(Vec::as_slice).filter(|l| l.len() >= 2).collect();
    let mut rings = Vec::new();
    while !open.is_empty() {
        let mut ring = open.remove(0).to_vec();
        while ring.first() != ring.last() {
            let end = ring[ring.len() - 1];
            let Some(next) = open.iter().position(|l| l.first() == Some(&end) || l.last() == Some(&end)) else { break };
            let line = open.remove(next);
            if line.first() == Some(&end) {
                ring.extend(&line[1..]);
            } else {
                ring.extend(line.iter().rev().skip(1));
            }
        }
        if ring.len() >= 4 && ring.first() == ring.last() {
            rings.push(ring);
        }
    }
    rings
}

/// The largest ring stands for a building of several parts. `None` when none closes.
fn outline(lines: &[Vec<LngLat>]) -> Option<Vec<LngLat>> {
    rings(lines).into_iter().reduce(|best, ring| if area(&ring) > area(&best) { ring } else { best })
}

pub(crate) struct Relation {
    building: Building,
    /// The ways of its outline.
    outer: Vec<f64>,
}

impl Relation {
    /// `None` when its outer ways enclose nothing.
    pub fn read(element: &Value, id: f64, tags: Vec<(String, String)>) -> Option<Relation> {
        let (mut walls, mut courts, mut outer) = (Vec::new(), Vec::new(), Vec::new());
        for m in element.get("members")?.as_array()? {
            let text = |key: &str| m.get(key).and_then(Value::as_str);
            let Some(line) = m.get("geometry").and_then(Value::as_array).filter(|_| text("type") == Some("way")) else { continue };
            let line: Vec<LngLat> = line.iter().map(point_of).collect();
            if !line.iter().all(|p| valid(*p)) {
                continue;
            }
            if text("role") == Some("inner") {
                courts.push(line);
            } else {
                walls.push(line);
                outer.push(number(m.get("ref")));
            }
        }
        let building = Building { id: JsNum(id), tags, ring: outline(&walls)?, holes: rings(&courts), relation: true };
        Some(Relation { building, outer })
    }
}

/// Add the relations to the buildings drawn as one way each. Where a way of the outline is a building itself, that one stands for both (one
/// house, one key); it takes over the address and the courtyards it does not have when it is the whole outline. How many went that way.
pub(crate) fn add(relations: Vec<Relation>, buildings: &mut Vec<Building>) -> usize {
    let known: HashMap<u64, usize> = buildings.iter().enumerate().map(|(i, b)| (b.id.0.to_bits(), i)).collect();
    let mut merged = 0;
    for Relation { building: relation, outer } in relations {
        let Some(&at) = outer.iter().find_map(|id| known.get(&id.to_bits())) else {
            buildings.push(relation);
            continue;
        };
        merged += 1;
        let building = &mut buildings[at];
        if outer.len() == 1 {
            let numbered = |tags: &[(String, String)]| tag(tags, "addr:housenumber").is_some();
            if numbered(&relation.tags) && !numbered(&building.tags) {
                // whole or not at all: a number of the one on a street of the other would be an address nobody has
                building.tags.retain(|(k, _)| !k.starts_with("addr:"));
                building.tags.extend(relation.tags.into_iter().filter(|(k, _)| k.starts_with("addr:")));
            }
            building.holes = relation.holes;
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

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
