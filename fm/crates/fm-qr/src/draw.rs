//! The squares of a QR code.
use qrcodegen::{QrCode, QrCodeEcc};

/// The empty margin around a code, in squares: readers need it to tell the code from what surrounds it (ISO/IEC 18004).
pub const QUIET: usize = 4;

/// A code with its margin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Squares {
    side: usize,
    dark: Vec<bool>,
}

/// The code of a text, `None` when it is too long for one. Up to 15 % of it may be dirty or covered (level M).
pub fn draw(text: &str) -> Option<Squares> {
    let code = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let side = code.size() as usize + 2 * QUIET;
    let quiet = QUIET as i32;
    // outside of the code every square is light
    let dark = (0..side * side).map(|at| code.get_module((at % side) as i32 - quiet, (at / side) as i32 - quiet)).collect();
    Some(Squares { side, dark })
}

impl Squares {
    /// How many squares the picture is wide and high.
    pub fn side(&self) -> usize {
        self.side
    }

    /// Whether the square is dark.
    pub fn dark(&self, x: usize, y: usize) -> bool {
        x < self.side && y < self.side && self.dark[y * self.side + x]
    }

    /// The dark squares as the data of an SVG path. Neighbours in a row are one bar: fewer shapes, and no hairlines between them.
    pub fn path(&self) -> String {
        let mut path = String::new();
        for (y, row) in self.dark.chunks(self.side).enumerate() {
            let mut x = 0;
            for bar in row.chunk_by(|a, b| a == b) {
                if bar[0] {
                    let n = bar.len();
                    path.push_str(&format!("M{x} {y}h{n}v1h-{n}z"));
                }
                x += bar.len();
            }
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_fits_and_keeps_its_margin() {
        let code = draw("https://flyer-map.example.org/#code=ABCDE-FGHJK").unwrap();
        assert!(code.side() <= 41, "coarse enough for an old camera: {} squares", code.side());
        for n in 0..code.side() {
            for edge in (0..QUIET).chain(code.side() - QUIET..code.side()) {
                assert!(!code.dark(n, edge) && !code.dark(edge, n), "the margin is empty");
            }
        }
        // the corner marks of every code are seven wide: the first bar begins at the margin
        assert!(code.path().starts_with(&format!("M{QUIET} {QUIET}h7v1h-7z")));
    }

    #[test]
    fn what_is_too_long_has_no_code() {
        assert_eq!(draw(&"x".repeat(3000)), None);
    }
}
