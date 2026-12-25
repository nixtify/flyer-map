//! Format 2: a piece as few bytes. Everything is a whole number, written as the difference to the one before it, in as many bytes as it
//! needs; coordinates count in steps of 1e-7 degrees, the grid OpenStreetMap itself keeps, so nothing is lost.
//!
//! ```text
//! "FMK" 2 · engine · cell x, y · names, each once · streets by the way they are cut from · houses by their street
//! ```
//!
//! The order is a rule of the format and does not come from the input: the same content gives the same bytes. What does not fit the short
//! form (a key that is not the numbers of OpenStreetMap, an outline that is not closed) has a long one. Every key stands for one thing: of
//! two with the same key the first in the order of their content is kept.
//! The two halves mirror each other: [`write`] and [`read`].
mod key;
mod read;
mod write;

pub use read::read;
pub use write::write;

/// Steps per degree.
const SCALE: f64 = 1e7;
/// The ends of the earth, in steps.
const EAST_MOST: i64 = 1_800_000_000;
const NORTH_MOST: i64 = 900_000_000;
/// No text of map data is longer (the clean-up cuts tags at 200 characters): a reader takes no more, whatever the bytes claim.
const MAX_TEXT: usize = 1024;
/// Half the side of the small square that stands for a house of which only the address point is known, in steps.
const SQUARE: i64 = 300;

type Point = [i64; 2];

/// What the first number of a group of street pieces says.
mod street {
    pub const TEXT: u64 = 1;
    pub const PATH: u64 = 2;
    pub const PARTS: u64 = 4;
    pub const AGAIN: u64 = 8;
}

/// What the first number of a house says: two bits for the kind of its key, two for its street, then what it has.
mod house {
    pub const TEXT: u64 = 3;
    pub const NO_STREET: u64 = 0;
    pub const STREET_HERE: u64 = 1 << 2;
    pub const STREET_ELSEWHERE: u64 = 2 << 2;
    pub const STREET: u64 = 3 << 2;
    pub const ADDR: u64 = 1 << 4;
    pub const MORE: u64 = 1 << 5;
    pub const HOLES: u64 = 1 << 6;
}

/// The corners of the small square around an address point, as the engine draws it.
fn square([x, y]: Point) -> [Point; 5] {
    [[x - SQUARE, y - SQUARE], [x + SQUARE, y - SQUARE], [x + SQUARE, y + SQUARE], [x - SQUARE, y + SQUARE], [x - SQUARE, y - SQUARE]]
}
