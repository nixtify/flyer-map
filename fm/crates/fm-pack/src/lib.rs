//! The raw map data of a cell, as the map source gives it: the box to ask for, the Overpass query, and the answer cleaned up into what the
//! street engine reads (`normalize`). No I/O: the device asks the source (ARCHITEKTUR.md §5). The clean-up of roads, ways and address nodes
//! gives the same results as the TypeScript of v5 (golden vectors in `tests/vectors/pack.json`, recorded from it).
mod gather;
mod js;
mod normalize;
mod plan;
mod relation;

pub use gather::Gather;
pub use normalize::{normalize, Address, Building, NormalizeError, PackStats, RawOsm, Way};
pub use plan::{overpass_query, padded_bbox, Bbox, LngLat};
pub use relation::{is_building, Member};
