//! Step 5: houses from buildings (with their address, or the address node inside or next to them) and from address nodes that belong to no building.
use super::{
    addresses::{Addresses, Said},
    *,
};

pub(super) fn derive_houses(raw: &RawOsm, frame: &Frame, seg_grid: &mut Grid, indexed: &[Indexed], segments: &[Segment], diag: &mut Diagnostics) -> Vec<House> {
    let mut addresses = Addresses::new(raw, frame);
    let mut buildings: Vec<&RawBuilding> = raw.buildings.iter().collect();
    buildings.sort_by_key(|b| (b.id, b.relation));
    let mut houses: Vec<House> = Vec::new();
    let mut scratch: Vec<u32> = Vec::new();
    for building in &buildings {
        if building.ring.len() < 4 {
            bump(&mut diag.buildings_skipped, "degenerate_ring".into());
            continue;
        }
        let middle = ring_centroid(&building.ring);
        let Said { number, street, more, entrance } = addresses.of(building, middle, frame);
        let evidence = match classify_building(&building.tags, number.is_some()) {
            BuildingVerdict::Keep(e) => e,
            BuildingVerdict::Drop(reason) => {
                bump(&mut diag.buildings_skipped, reason);
                continue;
            }
        };
        let house = House {
            id: format!("{}{}", if building.relation { 'r' } else { 'h' }, building.id),
            osm_id: building.id,
            source: Source::Building,
            number,
            street,
            more,
            ring: building.ring.clone(),
            holes: building.holes.clone(),
            center: seat(building, middle, entrance, frame),
            parent: None,
            measure: None,
            street_parent: None,
            evidence,
        };
        houses.push(assign_parent(house, frame, seg_grid, indexed, segments, &mut scratch, diag));
    }

    // address nodes that belong to no building become small point-houses
    let mut building_grid = Grid::new(0.001);
    for b in &raw.buildings {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &b.ring {
            if p[0] < min_x {
                min_x = p[0];
            }
            if p[0] > max_x {
                max_x = p[0];
            }
            if p[1] < min_y {
                min_y = p[1];
            }
            if p[1] > max_y {
                max_y = p[1];
            }
        }
        if !min_x.is_finite() {
            // an empty ring has an infinite box in JS too and never matches
            building_grid.insert([f64::MAX, f64::MAX, f64::MAX, f64::MAX]);
        } else {
            building_grid.insert([min_x, min_y, max_x, max_y]);
        }
    }
    for node in addresses.left() {
        let [nx, ny] = node.point;
        building_grid.search([nx, ny, nx, ny], &mut scratch);
        if scratch.iter().any(|&b| raw.buildings[b as usize].holds(node.point)) {
            continue;
        }
        let d = 0.00003;
        let house = House {
            id: format!("a{}", node.id),
            osm_id: node.id,
            source: Source::AddressNode,
            number: Some(js_trim(&node.tags["addr:housenumber"]).to_string()),
            street: trimmed(&node.tags, "addr:street"),
            more: Vec::new(),
            ring: vec![[nx - d, ny - d], [nx + d, ny - d], [nx + d, ny + d], [nx - d, ny + d], [nx - d, ny - d]],
            holes: Vec::new(),
            center: node.point,
            parent: None,
            measure: None,
            street_parent: None,
            evidence: Evidence::AddressNode,
        };
        houses.push(assign_parent(house, frame, seg_grid, indexed, segments, &mut scratch, diag));
    }
    houses
}

/// Where a building is counted, tapped and measured from: its middle. Where the middle is not in the building (a block around a courtyard,
/// an L), its entrance, else the corner nearest to the middle.
fn seat(building: &RawBuilding, middle: LngLat, entrance: Option<LngLat>, frame: &Frame) -> LngLat {
    if building.holds(middle) {
        return middle;
    }
    let [x, y] = frame.to_xy(middle);
    let away = |p: &LngLat| {
        let q = frame.to_xy(*p);
        (q[0] - x).hypot(q[1] - y)
    };
    let corners = building.holes.iter().chain([&building.ring]).flatten();
    entrance.or_else(|| corners.min_by(|a, b| away(a).total_cmp(&away(b))).copied()).unwrap_or(middle)
}
