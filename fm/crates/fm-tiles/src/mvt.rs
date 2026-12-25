//! Writing a vector tile (Mapbox Vector Tile 2.1): layers of numbered points, lines and outlines, each with small whole numbers as
//! properties. Only what we draw.
use crate::clip::Point;

/// Units along the edge of a tile.
pub const EXTENT_BITS: u32 = 12;

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    Point = 1,
    Line = 2,
    Ring = 3,
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn number(out: &mut Vec<u8>, field: u64, v: u64) {
    varint(out, field << 3);
    varint(out, v);
}

fn bytes(out: &mut Vec<u8>, field: u64, data: &[u8]) {
    varint(out, field << 3 | 2);
    varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

/// One layer being written. The name of a property is its place in `names`; its values are 0 to 3, and 0 is not written.
pub struct Layer {
    name: &'static str,
    names: &'static [&'static str],
    features: Vec<u8>,
    /// The paths of the feature being written, and where its last one ended.
    geometry: Vec<u8>,
    at: Point,
    clean: Vec<Point>,
    feature: Vec<u8>,
}

/// The largest value a property can have.
const MOST: u8 = 3;

impl Layer {
    pub fn new(name: &'static str, names: &'static [&'static str]) -> Self {
        Layer { name, names, features: Vec::new(), geometry: Vec::new(), at: [0; 2], clean: Vec::new(), feature: Vec::new() }
    }

    /// A path of the next feature, in units of the tile. Points that fall on one another are left out; what is then no line or no outline
    /// any more is not written, and `false`.
    pub fn path(&mut self, shape: Shape, points: &[Point]) -> bool {
        self.clean.clear();
        self.clean.extend_from_slice(points);
        self.clean.dedup();
        let ring = shape == Shape::Ring;
        while ring && self.clean.len() > 1 && self.clean.first() == self.clean.last() {
            self.clean.pop();
        }
        let least = match shape {
            Shape::Point => 1,
            Shape::Line => 2,
            Shape::Ring => 3,
        };
        if self.clean.len() < least {
            return false;
        }
        for (n, p) in self.clean.iter().enumerate() {
            match n {
                0 => varint(&mut self.geometry, 1 | 1 << 3),
                1 => varint(&mut self.geometry, 2 | (self.clean.len() as u64 - 1) << 3),
                _ => {}
            }
            for (to, from) in p.iter().zip(self.at) {
                let d = i64::from(*to) - i64::from(from);
                varint(&mut self.geometry, ((d << 1) ^ (d >> 63)) as u64);
            }
            self.at = *p;
        }
        if ring {
            varint(&mut self.geometry, 7 | 1 << 3);
        }
        true
    }

    /// The feature of the paths given since the last one; nothing without any.
    pub fn feature(&mut self, id: u64, shape: Shape, props: &[u8]) {
        if self.geometry.is_empty() {
            return;
        }
        let mut tags = Vec::with_capacity(2 * props.len());
        for (i, v) in props.iter().enumerate().filter(|(_, v)| **v > 0) {
            varint(&mut tags, i as u64);
            varint(&mut tags, u64::from((*v).min(MOST)) - 1);
        }
        self.feature.clear();
        number(&mut self.feature, 1, id);
        if !tags.is_empty() {
            bytes(&mut self.feature, 2, &tags);
        }
        number(&mut self.feature, 3, shape as u64);
        bytes(&mut self.feature, 4, &self.geometry);
        bytes(&mut self.features, 2, &self.feature);
        self.geometry.clear();
        self.at = [0; 2];
    }

    /// Append the layer to a tile; one without features is left out.
    pub fn write(&self, tile: &mut Vec<u8>) {
        if self.features.is_empty() {
            return;
        }
        let mut out = Vec::with_capacity(self.features.len() + 64);
        number(&mut out, 15, 2);
        bytes(&mut out, 1, self.name.as_bytes());
        out.extend_from_slice(&self.features);
        for name in self.names {
            bytes(&mut out, 3, name.as_bytes());
        }
        for v in 1..=MOST {
            // a value: field 5, an unsigned whole number
            bytes(&mut out, 4, &[5 << 3, v]);
        }
        number(&mut out, 5, 1 << EXTENT_BITS);
        bytes(tile, 3, &out);
    }
}
