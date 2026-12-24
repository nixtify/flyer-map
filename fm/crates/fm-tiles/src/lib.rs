//! What the map draws of houses and street pieces, as vector tiles (ARCHITEKTUR.md §5). The map asks for a tile when it comes into view and
//! gets the few houses in it, however large the city is; nothing is made for what nobody looks at. A tile carries the statuses known when
//! it was made. What changes afterwards the map is told by number, without making the tile again.
mod clip;
mod ground;
mod mvt;
mod sheet;

pub use sheet::{number, Sheet, FIRST_ZOOM, LAST_ZOOM, RINGS_FROM, STREETS_FROM};

/// The layers of a tile, as the style of the map names them.
pub const HOUSES: &str = "houses";
pub const DOTS: &str = "dots";
pub const STREETS: &str = "streets";
