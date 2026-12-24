//! Finding QR codes in a picture.
use rqrr::PreparedImage;

/// A picture as the canvas of a browser gives it: four bytes a pixel (red, green, blue, opacity), row by row.
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
    rgba: &'a [u8],
    width: usize,
}

impl<'a> Picture<'a> {
    /// `None` when the bytes are no picture of this width.
    pub fn new(rgba: &'a [u8], width: usize) -> Option<Picture<'a>> {
        (width > 0 && !rgba.is_empty() && rgba.len().is_multiple_of(width * 4)).then_some(Picture { rgba, width })
    }

    fn height(&self) -> usize {
        self.rgba.len() / 4 / self.width
    }

    /// How bright a pixel is (ITU-R BT.601, in 256ths).
    fn brightness(&self, x: usize, y: usize) -> u8 {
        let at = (y * self.width + x) * 4;
        let [r, g, b] = [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2]].map(u32::from);
        ((77 * r + 150 * g + 29 * b) >> 8) as u8
    }
}

/// The texts of all codes that can be read in the picture. Codes that are there but damaged or half in view are left out: the next picture
/// of the camera shows them better.
pub fn read(picture: Picture) -> Vec<String> {
    let mut prepared = PreparedImage::prepare_from_greyscale(picture.width, picture.height(), |x, y| picture.brightness(x, y));
    prepared.detect_grids().into_iter().filter_map(|grid| grid.decode().ok()).map(|(_, text)| text).collect()
}
