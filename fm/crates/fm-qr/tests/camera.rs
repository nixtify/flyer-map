//! What is drawn can be read again, from pictures as a phone takes them: small, turned, tilted, dim, noisy.
use fm_qr::{draw, read, Picture, Squares};

const LINK: &str = "https://flyer-map-8.example.workers.dev/#code=ABCDE-FGHJK";

/// A picture of a code on a grey wall. `turn` in degrees, `scale` in pixels a square, `tilt` how much smaller the far edge is.
struct Shot {
    width: usize,
    height: usize,
    scale: f64,
    turn: f64,
    tilt: f64,
    noise: u32,
    /// How bright white is on the left and on the right.
    light: (f64, f64),
}

const PLAIN: Shot = Shot { width: 640, height: 480, scale: 6.0, turn: 0.0, tilt: 0.0, noise: 0, light: (255.0, 255.0) };

impl Shot {
    fn take(&self, code: &Squares) -> Vec<u8> {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let mut random = 1u32;
        let mut rgba = Vec::with_capacity(self.width * self.height * 4);
        for y in 0..self.height {
            for x in 0..self.width {
                let (dx, dy) = (x as f64 - self.width as f64 / 2.0, y as f64 - self.height as f64 / 2.0);
                let near = 1.0 + self.tilt * dy / self.height as f64;
                let half = code.side() as f64 / 2.0;
                let (u, v) = ((dx * cos + dy * sin) / (self.scale * near) + half, (dy * cos - dx * sin) / (self.scale * near) + half);
                let on_code = u >= 0.0 && v >= 0.0 && u < code.side() as f64 && v < code.side() as f64;
                let paper = if !on_code {
                    0.6
                } else if code.dark(u as usize, v as usize) {
                    0.15
                } else {
                    1.0
                };
                let white = self.light.0 + (self.light.1 - self.light.0) * x as f64 / self.width as f64;
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let grain = f64::from((random >> 16) % (2 * self.noise + 1)) - f64::from(self.noise);
                let grey = (paper * white + grain).clamp(0.0, 255.0) as u8;
                rgba.extend([grey, grey, grey, 255]);
            }
        }
        rgba
    }

    fn read(&self, code: &Squares) -> Vec<String> {
        read(Picture::new(&self.take(code), self.width).unwrap())
    }
}

#[test]
fn a_code_is_read_as_a_phone_sees_it() {
    let code = draw(LINK).unwrap();
    let shots = [
        ("plain", PLAIN),
        ("far away", Shot { scale: 3.0, ..PLAIN }),
        ("turned", Shot { turn: 31.0, ..PLAIN }),
        ("upside down", Shot { turn: 180.0, ..PLAIN }),
        ("tilted", Shot { tilt: 0.35, turn: 8.0, ..PLAIN }),
        ("dim and grainy", Shot { light: (90.0, 90.0), noise: 12, ..PLAIN }),
        ("half in the shadow", Shot { light: (255.0, 100.0), noise: 8, ..PLAIN }),
        ("held upright", Shot { width: 480, height: 640, ..PLAIN }),
    ];
    for (name, shot) in shots {
        assert_eq!(shot.read(&code), [LINK], "{name}");
    }
}

#[test]
fn colours_count_by_how_bright_they_are() {
    let code = draw(LINK).unwrap();
    let mut rgba = PLAIN.take(&code);
    for pixel in rgba.chunks_mut(4) {
        // dark blue on yellow
        let dark = pixel[0] < 100;
        pixel.copy_from_slice(if dark { &[10, 10, 160, 255] } else { &[250, 230, 60, 255] });
    }
    assert_eq!(read(Picture::new(&rgba, PLAIN.width).unwrap()), [LINK]);
}

#[test]
fn pictures_without_a_code_give_nothing() {
    let code = draw(LINK).unwrap();
    // only a part is in view
    assert!(Shot { scale: 24.0, ..PLAIN }.read(&code).is_empty());
    let mut random = 7u32;
    for round in 0..40 {
        let (width, height) = (40 + round * 7, 30 + round * 5);
        let noise: Vec<u8> = (0..width * height * 4)
            .map(|_| {
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (random >> 24) as u8
            })
            .collect();
        assert!(read(Picture::new(&noise, width).unwrap()).is_empty());
    }
    for (bytes, width) in [(0, 10), (10, 0), (7, 1), (44, 10)] {
        assert!(Picture::new(&vec![0; bytes], width).is_none(), "{bytes} bytes are no picture {width} wide");
    }
    for grey in [0, 128, 255] {
        assert!(read(Picture::new(&[grey; 4], 1).unwrap()).is_empty(), "one pixel");
        assert!(read(Picture::new(&[grey; 64 * 64 * 4], 64).unwrap()).is_empty(), "one colour");
    }
}

/// Damaged codes must never stop the reader (it runs for every picture of the camera).
#[test]
fn a_damaged_code_is_read_right_or_not_at_all() {
    let code = draw(LINK).unwrap();
    let whole = Shot { width: 320, height: 240, scale: 4.0, ..PLAIN }.take(&code);
    let mut random = 99u32;
    let mut read_anyway = 0;
    for spots in 0..120 {
        let mut rgba = whole.clone();
        for _ in 0..spots / 4 {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (x, y, grey) = ((random >> 8) as usize % 300, (random >> 17) as usize % 220, (random >> 4) as u8);
            for (dx, dy) in (0..14).flat_map(|dx| (0..14).map(move |dy| (dx, dy))) {
                let at = ((y + dy) * 320 + x + dx) * 4;
                rgba[at..at + 3].fill(grey);
            }
        }
        for text in read(Picture::new(&rgba, 320).unwrap()) {
            assert_eq!(text, LINK);
            read_anyway += 1;
        }
    }
    assert!(read_anyway > 10, "some dirt does not matter ({read_anyway} of 120)");
}
