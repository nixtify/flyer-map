//! One Gebiet laid out for drawing: its houses and street pieces in whole numbers, found by place.
use fm_field::{Field, LngLat};
use std::collections::BTreeMap;

/// A place on the flat map (Web Mercator), the whole world being 2^32 wide: a centimetre, and a tile is a shift away.
pub type Spot = [u32; 2];

pub fn spot(p: LngLat) -> Spot {
    let wide = f64::from(u32::MAX) + 1.0;
    let sin = p[1].to_radians().sin().clamp(-0.9999, 0.9999);
    let x = (p[0] + 180.0) / 360.0;
    let y = 0.5 - ((1.0 + sin) / (1.0 - sin)).ln() / (4.0 * std::f64::consts::PI);
    // (a float turned into a whole number stops at its ends)
    [(x * wide).round() as u32, (y * wide).round() as u32]
}

/// A part of the map, both ends included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub min: Spot,
    pub max: Spot,
}

impl Part {
    fn of(spots: &[Spot]) -> Option<Part> {
        let first = *spots.first()?;
        Some(spots.iter().fold(Part { min: first, max: first }, |b, p| Part {
            min: [b.min[0].min(p[0]), b.min[1].min(p[1])],
            max: [b.max[0].max(p[0]), b.max[1].max(p[1])],
        }))
    }
    pub fn wider(self, by: u32) -> Part {
        Part { min: self.min.map(|v| v.saturating_sub(by)), max: self.max.map(|v| v.saturating_add(by)) }
    }
    pub fn meets(&self, other: &Part) -> bool {
        (0..2).all(|i| self.min[i] <= other.max[i] && other.min[i] <= self.max[i])
    }
}

/// Houses or street pieces: the paths of all of them one after the other, and which lie where. The first path of a house is its outline, the
/// others are its courtyards.
#[derive(Default)]
pub struct Things {
    points: Vec<Spot>,
    /// Where the points of each path begin; one more at the end.
    paths: Vec<u32>,
    /// Where the paths of each begin; one more at the end.
    from: Vec<u32>,
    pub status: Vec<u8>,
    /// Numbers by the square their first point lies in (squares of tiles at [`SQUARE_ZOOM`]).
    squares: BTreeMap<(u32, u32), Vec<u32>>,
    /// How far the largest of them reaches from its first point.
    reach: u32,
}

const SQUARE_ZOOM: u32 = 15;

fn square(p: Spot) -> (u32, u32) {
    (p[0] >> (32 - SQUARE_ZOOM), p[1] >> (32 - SQUARE_ZOOM))
}

impl Things {
    fn new(shapes: impl Iterator<Item = Vec<Vec<Spot>>>) -> Self {
        let mut out = Things { paths: vec![0], from: vec![0], ..Things::default() };
        for (n, shape) in shapes.enumerate() {
            if let Some(&first) = shape.first().and_then(|path| path.first()) {
                out.squares.entry(square(first)).or_default().push(n as u32);
                let far = shape.iter().flatten().flat_map(|p| [p[0].abs_diff(first[0]), p[1].abs_diff(first[1])]).max().unwrap_or(0);
                out.reach = out.reach.max(far);
            }
            for path in shape {
                out.points.extend(path);
                out.paths.push(out.points.len() as u32);
            }
            out.from.push(out.paths.len() as u32 - 1);
            out.status.push(0);
        }
        out
    }

    pub fn paths(&self, n: u32) -> impl Iterator<Item = &[Spot]> {
        let paths = self.from[n as usize] as usize..self.from[n as usize + 1] as usize;
        paths.map(|p| &self.points[self.paths[p] as usize..self.paths[p + 1] as usize])
    }

    /// The numbers of those that touch `part`.
    pub fn within(&self, part: Part) -> impl Iterator<Item = u32> + '_ {
        let looked = part.wider(self.reach);
        let ((x0, y0), (x1, y1)) = (square(looked.min), square(looked.max));
        self.squares
            .range((x0, y0)..=(x1, y1))
            .filter(move |((_, y), _)| (y0..=y1).contains(y))
            .flat_map(|(_, numbers)| numbers)
            .copied()
            .filter(move |&n| self.paths(n).next().and_then(Part::of).is_some_and(|b| b.meets(&part)))
    }
}

pub struct Ground {
    /// Outlines and courtyards, open (the first point is not repeated).
    pub rings: Things,
    /// Where each house is counted.
    pub dots: Things,
    pub streets: Things,
    /// The street pieces that are [`fm_field::bare`].
    pub bare: Vec<bool>,
    pub part: Option<Part>,
}

/// An outline as a tile wants it: open, and clockwise on the screen; a courtyard the other way round.
fn outline(ring: &[LngLat], courtyard: bool) -> Vec<Spot> {
    let mut spots: Vec<Spot> = ring.iter().map(|p| spot(*p)).collect();
    if spots.len() > 1 && spots.first() == spots.last() {
        spots.pop();
    }
    let Some(&zero) = spots.first() else { return spots };
    let from = |p: Spot| [0, 1].map(|i| i128::from(p[i]) - i128::from(zero[i]));
    let twice: i128 = (0..spots.len()).map(|i| (from(spots[i]), from(spots[(i + 1) % spots.len()]))).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
    if (twice < 0) != courtyard {
        spots.reverse();
    }
    spots
}

impl Ground {
    pub fn new(field: &Field) -> Self {
        let rings =
            Things::new(field.houses.iter().map(|h| std::iter::once(outline(&h.ring, false)).chain(h.holes.iter().map(|hole| outline(hole, true))).collect()));
        let dots = Things::new(field.houses.iter().map(|h| vec![vec![spot(h.at)]]));
        let streets = Things::new(field.streets.iter().map(|s| vec![s.line.iter().map(|p| spot(*p)).collect()]));
        let all: Vec<Spot> = [&rings, &dots, &streets].iter().filter_map(|t| Part::of(&t.points)).flat_map(|p| [p.min, p.max]).collect();
        Ground { rings, dots, streets, bare: fm_field::bare(field), part: Part::of(&all) }
    }
}
