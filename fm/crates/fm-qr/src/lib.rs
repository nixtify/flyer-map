//! QR codes, both ways (docs/ARCHITEKTUR.md §5b): `draw` makes the squares of a text for the screen, `read` finds the texts in a picture of
//! the camera. What a text means is not known here.
mod draw;
mod read;

pub use draw::{draw, Squares, QUIET};
pub use read::{read, Picture};
