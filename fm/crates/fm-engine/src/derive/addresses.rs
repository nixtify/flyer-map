//! The address points of the raw data, and what they say about a building: the number and the street it goes by, and its further addresses.
use super::*;

/// What a building goes by.
pub(super) struct Said {
    pub number: Option<String>,
    pub street: Option<String>,
    pub more: Vec<Address>,
    /// Where the point with this number stands, when one stands inside.
    pub entrance: Option<LngLat>,
}

/// The points that carry a house number, in the order of their ids.
pub(super) struct Addresses<'a> {
    nodes: Vec<&'a RawAddressNode>,
    xy: Vec<[f64; 2]>,
    grid: Grid,
    found: Vec<u32>,
    /// Gave a building its number: not a house of its own as well.
    used: Vec<bool>,
}

fn number_of(node: &RawAddressNode) -> Option<String> {
    non_empty(trimmed(&node.tags, "addr:housenumber"))
}
fn street_of(node: &RawAddressNode) -> Option<String> {
    non_empty(trimmed(&node.tags, "addr:street"))
}

impl<'a> Addresses<'a> {
    pub fn new(raw: &'a RawOsm, frame: &Frame) -> Self {
        let mut nodes: Vec<&RawAddressNode> = raw.addresses.iter().filter(|n| number_of(n).is_some()).collect();
        nodes.sort_by_key(|n| n.id);
        let xy: Vec<[f64; 2]> = nodes.iter().map(|n| frame.to_xy(n.point)).collect();
        let mut grid = Grid::new(64.0);
        for p in &xy {
            grid.insert([p[0], p[1], p[0], p[1]]);
        }
        let used = vec![false; nodes.len()];
        Addresses { nodes, xy, grid, found: Vec::new(), used }
    }

    /// The points in a box around `center`, as (distance to it, place), the nearest first.
    fn near(&mut self, area: [f64; 4], center: [f64; 2]) -> Vec<(f64, usize)> {
        self.grid.search(area, &mut self.found);
        let mut near: Vec<(f64, usize)> =
            self.found.iter().map(|&i| i as usize).map(|i| ((self.xy[i][0] - center[0]).hypot(self.xy[i][1] - center[1]), i)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        near
    }

    /// The building's own tags come first. What they leave open the points inside it say, the one nearest its middle before the others;
    /// a building without any takes a point right beside its middle.
    pub fn of(&mut self, building: &RawBuilding, center: LngLat, frame: &Frame) -> Said {
        let middle = frame.to_xy(center);
        let mut around = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in &building.ring {
            let [x, y] = frame.to_xy(*p);
            around = [around[0].min(x), around[1].min(y), around[2].max(x), around[3].max(y)];
        }
        let mut inside = self.near(around, middle);
        inside.retain(|(_, i)| building.holds(self.nodes[*i].point));

        let mut number = non_empty(trimmed(&building.tags, "addr:housenumber"));
        let mut street = non_empty(trimmed(&building.tags, "addr:street"));
        if number.is_none() {
            let first = inside.first().copied().or_else(|| {
                let snap = ADDRESS_NODE_SNAP;
                let beside = self.near([middle[0] - snap, middle[1] - snap, middle[0] + snap, middle[1] + snap], middle);
                // a point in the courtyard belongs to what stands there
                beside.into_iter().find(|(d, i)| *d <= snap && !building.in_hole(self.nodes[*i].point))
            });
            if let Some((_, i)) = first {
                self.used[i] = true;
                number = number_of(self.nodes[i]);
                street = street.or_else(|| street_of(self.nodes[i]));
            }
        }
        // "5;7" or "5, 7" says 5 and 7
        let numbers: Vec<&str> = number.iter().flat_map(|n| n.split([';', ',']).map(js_trim).chain([n.as_str()])).collect();
        let street = street
            .or_else(|| inside.iter().map(|(_, i)| self.nodes[*i]).filter(|n| number_of(n).is_some_and(|n| numbers.contains(&n.as_str()))).find_map(street_of));
        let entrance = inside.iter().map(|(_, i)| self.nodes[*i]).find(|n| number_of(n).is_some_and(|n| numbers.contains(&n.as_str()))).map(|n| n.point);
        let mut more: Vec<Address> = inside
            .iter()
            .map(|(_, i)| self.nodes[*i])
            .filter_map(|n| Some(Address { street: street_of(n).or_else(|| street.clone()), number: number_of(n)? }))
            .filter(|a| a.street != street || !numbers.contains(&a.number.as_str()))
            .collect();
        // its own street first, then the others; the numbers as one counts them
        more.sort_by_cached_key(|a| {
            let digits = a.number.bytes().take_while(u8::is_ascii_digit).count();
            (a.street != street, a.street.clone(), a.number[..digits].parse::<u32>().unwrap_or(u32::MAX), a.number.clone())
        });
        more.dedup();
        Said { number, street, more, entrance }
    }

    /// The points that gave no building its number.
    pub fn left(&self) -> impl Iterator<Item = &'a RawAddressNode> + '_ {
        self.nodes.iter().zip(&self.used).filter(|(_, used)| !**used).map(|(n, _)| *n)
    }
}
