//! A picture the person picked, made small enough to be sent. It is drawn anew, so nothing goes along but what can be seen: no place, no time and
//! no name of the device, which a photo carries.
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{CanvasRenderingContext2d, File, HtmlCanvasElement, HtmlImageElement, Url};

/// A larger file is not opened: an old phone has no room for the picture in it.
const LARGEST_FILE: f64 = 25e6;
/// So many pixels are enough to read the screen of a phone. (Not a longest side: a long picture of a scrolled page would become a thread.)
const PIXELS: f64 = 1.3e6;
const JPEG: &str = "image/jpeg";

/// Why a picture is not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    TooLarge,
    Unreadable,
}

/// The sizes and qualities to try, one smaller than the other, for a picture of `width` × `height`.
fn attempts(width: u32, height: u32) -> impl Iterator<Item = (u32, u32, f64)> {
    let (w, h) = (f64::from(width), f64::from(height));
    let fits = (PIXELS / (w * h)).sqrt().min(1.0);
    [(1.0, 0.8), (1.0, 0.6), (0.75, 0.6), (0.5, 0.6), (0.35, 0.5)].into_iter().map(move |(scale, quality)| {
        let side = |s: f64| (s * fits * scale).round().max(1.0) as u32;
        (side(w), side(h), quality)
    })
}

/// The picture in `file` as a JPEG in base64 of at most `most` characters.
pub async fn small(file: &File, most: usize) -> Result<String, Unfit> {
    if file.size() > LARGEST_FILE {
        return Err(Unfit::TooLarge);
    }
    shrink(file, most).await.ok_or(Unfit::Unreadable)
}

async fn shrink(file: &File, most: usize) -> Option<String> {
    let url = Url::create_object_url_with_blob(file).ok()?;
    let image = HtmlImageElement::new().ok()?;
    image.set_src(&url);
    let opened = JsFuture::from(image.decode()).await.is_ok();
    let jpeg = opened.then(|| attempts(image.natural_width(), image.natural_height()).find_map(|a| draw(&image, a).filter(|j| j.len() <= most))).flatten();
    let _ = Url::revoke_object_url(&url);
    jpeg
}

fn draw(image: &HtmlImageElement, (width, height, quality): (u32, u32, f64)) -> Option<String> {
    let canvas: HtmlCanvasElement = web_sys::window()?.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(width);
    canvas.set_height(height);
    let pen: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    let (w, h) = (f64::from(width), f64::from(height));
    // a JPEG has no see-through: what is empty would become black
    pen.set_fill_style_str("#fff");
    pen.fill_rect(0.0, 0.0, w, h);
    pen.draw_image_with_html_image_element_and_dw_and_dh(image, 0.0, 0.0, w, h).ok()?;
    let url = canvas.to_data_url_with_type_and_encoder_options(JPEG, &quality.into()).ok()?;
    url.strip_prefix("data:image/jpeg;base64,").map(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_shape_and_is_never_made_larger() {
        let first = |w, h| attempts(w, h).next().unwrap();
        assert_eq!(first(360, 740), (360, 740, 0.8));
        let (w, h, _) = first(1080, 2400);
        assert!((700..800).contains(&w) && (f64::from(h) / f64::from(w) - 2400.0 / 1080.0).abs() < 0.01, "{w} × {h}");
        let (w, h, _) = first(1080, 12_000);
        assert!(w > 330 && h > 3_500, "a long one can still be read: {w} × {h}");
        let sizes: Vec<u32> = attempts(4000, 3000).map(|(w, ..)| w).collect();
        assert!(sizes.windows(2).all(|p| p[1] <= p[0]) && sizes[4] < sizes[0] / 2, "{sizes:?}");
    }
}
