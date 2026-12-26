//! The sheet the map draws from: every Gebiet laid out, by its place on the sheet, and the tiles made of them.
use crate::{
    clip::{Frame, Point},
    ground::{Ground, Part, Spot, Things},
    mvt::{Layer, Shape, EXTENT_BITS},
    DOTS, HOUSES, STREETS,
};
use fm_field::Field;
use std::collections::{BTreeMap, BTreeSet};

/// The zoom steps tiles are made for. Closer in the map stretches those of the last one: their grid is under ten centimetres.
pub const FIRST_ZOOM: u8 = 12;
/// Four short of the last zoom of the map (22). Were it less, MapLibre would cut the closer tiles itself, from a store it keeps by address:
/// a tile made anew would go on showing what it held before.
pub const LAST_ZOOM: u8 = 18;
/// From here on a house is its outline, further out a dot.
pub const RINGS_FROM: u8 = 16;
pub const STREETS_FROM: u8 = 14;

/// How far what is drawn stands out over the edge of a tile, in its units (4096 to the tile, 512 pixels wide): half the width of a line. A
/// dot is drawn whole by the tile it lies in; one unit, because one on the very edge may be taken for the neighbour's.
const LINE_EDGE: u32 = 64;
const DOT_EDGE: u32 = 8;

/// A house or street piece has the number of its place in the field of its Gebiet, and the Gebiet a place on the sheet.
const PER_GEBIET: u64 = 1 << 20;

/// The number the map knows a house (or a street piece) by: the `index`-th of the Gebiet laid at `place`.
pub fn number(place: u32, index: u32) -> u64 {
    debug_assert!(u64::from(index) < PER_GEBIET);
    u64::from(place) * PER_GEBIET + u64::from(index)
}

#[derive(Default)]
pub struct Sheet {
    grounds: BTreeMap<u32, Ground>,
    shown: BTreeSet<u32>,
}

impl Sheet {
    /// Lay a Gebiet at `place`, in the stead of what lay there. Everything in it is open until told otherwise.
    pub fn lay(&mut self, place: u32, field: &Field) {
        self.grounds.insert(place, Ground::new(field));
    }

    /// Forget the Gebiet at `place`.
    pub fn lift(&mut self, place: u32) {
        self.grounds.remove(&place);
    }

    /// Which places the tiles show from now on. What is laid but not shown costs nothing but its memory.
    pub fn show(&mut self, places: &[u32]) {
        self.shown = places.iter().copied().collect();
    }

    /// Tell the statuses (0 open … 3) of the Gebiet at `place`: of its houses and of its street pieces, in the order of its field. A tile
    /// made from now on carries them. Lists of another length belong to another field and are refused.
    pub fn mark(&mut self, place: u32, houses: &[u8], streets: &[u8]) -> bool {
        let Some(g) = self.grounds.get_mut(&place) else { return false };
        if g.dots.status.len() != houses.len() || g.streets.status.len() != streets.len() {
            return false;
        }
        g.dots.status.copy_from_slice(houses);
        g.streets.status.copy_from_slice(streets);
        true
    }

    /// The tile `x`, `y` of zoom `z`; empty where nothing lies.
    pub fn tile(&self, z: u8, x: u32, y: u32) -> Vec<u8> {
        let mut out = Vec::new();
        if !(FIRST_ZOOM..=LAST_ZOOM).contains(&z) || x >> z != 0 || y >> z != 0 {
            return out;
        }
        let tile = Tile { origin: [x, y].map(|v| v << (32 - u32::from(z))), shift: 32 - u32::from(z) - EXTENT_BITS };
        let mut houses = Layer::new(HOUSES, &["s"]);
        let mut dots = Layer::new(DOTS, &["s"]);
        let mut streets = Layer::new(STREETS, &["s", "bare"]);
        let seen = tile.part(LINE_EDGE);
        for (&place, g) in self.shown.iter().filter_map(|p| Some((p, self.grounds.get(p)?))).filter(|(_, g)| g.part.is_some_and(|p| p.meets(&seen))) {
            if z >= RINGS_FROM {
                tile.draw(&mut houses, Shape::Ring, &g.rings, LINE_EDGE, |n| (number(place, n), [g.dots.status[n as usize], 0]));
            } else {
                tile.draw(&mut dots, Shape::Point, &g.dots, DOT_EDGE, |n| (number(place, n), [g.dots.status[n as usize], 0]));
            }
            if z >= STREETS_FROM {
                let props = |n: u32| (number(place, n), [g.streets.status[n as usize], u8::from(g.bare[n as usize])]);
                tile.draw(&mut streets, Shape::Line, &g.streets, LINE_EDGE, props);
            }
        }
        [streets, houses, dots].iter().for_each(|layer| layer.write(&mut out));
        out
    }
}

struct Tile {
    origin: Spot,
    shift: u32,
}

impl Tile {
    /// What the tile shows, and `edge` units around it.
    fn part(&self, edge: u32) -> Part {
        let last = (1u32 << (EXTENT_BITS + self.shift)) - 1;
        Part { min: self.origin, max: self.origin.map(|v| v + last) }.wider(edge << self.shift)
    }

    fn local(&self, p: Spot) -> Point {
        [0, 1].map(|i| {
            let d = i64::from(p[i]) - i64::from(self.origin[i]) + (1 << (self.shift - 1));
            (d >> self.shift) as i32
        })
    }

    fn draw(&self, layer: &mut Layer, shape: Shape, things: &Things, edge: u32, about: impl Fn(u32) -> (u64, [u8; 2])) {
        let frame = Frame { min: -(edge as i32), max: (1 << EXTENT_BITS) + edge as i32 };
        for n in things.within(self.part(edge)) {
            for (nth, path) in things.paths(n).enumerate() {
                let points: Vec<Point> = path.iter().map(|p| self.local(*p)).collect();
                let whole = points.iter().all(|p| frame.holds(*p));
                let cut = match shape {
                    _ if whole => vec![points],
                    Shape::Ring => vec![frame.ring(&points)],
                    Shape::Line => frame.line(&points),
                    Shape::Point => vec![],
                };
                let drawn = cut.into_iter().filter(|part| layer.path(shape, part)).count();
                // without its outline a house has no courtyards either
                if nth == 0 && drawn == 0 {
                    break;
                }
            }
            let (id, props) = about(n);
            layer.feature(id, shape, &props);
        }
    }
}
