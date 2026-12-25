//! Prepares the map of a whole city: reads an extract of OpenStreetMap, derives all of it at once with the same code the devices use for a
//! single cell, and lays the pieces out as files (`fm_maps::prepared`).
mod city;
mod day;
mod extract;
mod shelf;

pub use city::{prepare, Report};
pub use extract::{Content, Extract, Failure};
pub use shelf::Shelf;

/// `[west, south, east, north]`
pub type Area = [f64; 4];
