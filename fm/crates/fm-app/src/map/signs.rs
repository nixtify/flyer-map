//! The signs on the Gebiete: how far each is, in percent. The words of a map layer need the letters of a font server, which is not there
//! without a network. So a sign is a small picture drawn here in the font of the app, one for each percent that occurs, and the map draws it
//! like any symbol: it moves with the map, and of signs that would cover each other it leaves one away. The green says roughly the same.
use super::{
    areas,
    bridge::{self, MlMap},
    layers::{self, Colors, SIGNS},
};
use crate::text::t;
use fm_domain::GebietId;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// Height and letters of a sign, and the room beside the words (px).
const HEIGHT: f64 = 22.0;
const LETTERS: f64 = 13.0;
const BESIDE: f64 = 8.0;
/// As wide as a sign gets ("100 %"), px.
const WIDTH: f64 = 52.0;

/// Where the sign of a Gebiet stands, and its place in the order in which they find room.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub key: GebietId,
    pub at: [f64; 2],
    pub rank: usize,
    /// The first zoom step at which it is not larger than its Gebiet by more than half.
    pub from: i32,
}

impl Spot {
    pub fn of(key: GebietId, ring: &[[f64; 2]], rank: usize) -> Spot {
        let (at, width) = middle(ring);
        // the world is 512 px wide at zoom 0. Whole steps, because the map asks a filter only at those: at the step before the one the sign
        // fits in it still says something, further out it would only hide the green of its neighbours
        let from = (WIDTH * 360.0 / (512.0 * width.max(1e-9))).log2().floor() as i32;
        Spot { key, at, rank, from }
    }
}

pub(super) fn layer() -> Value {
    json!({"id": "signs", "type": "symbol", "source": SIGNS, "filter": [">=", ["zoom"], ["get", "from"]],
        "layout": {"icon-image": ["get", "icon"], "icon-padding": 2, "symbol-sort-key": ["get", "rank"]},
        // close in, the sign of the Gebiet worked in would lie on its houses
        "paint": {"icon-opacity": ["step", ["zoom"], 1, areas::HOUSES_FROM[1], areas::near(json!(0), json!(1))]}})
}

fn name(percent: Option<u32>) -> String {
    percent.map_or_else(|| "fm-sign-unknown".into(), |p| format!("fm-sign-{p}"))
}

fn words(percent: Option<u32>) -> String {
    percent.map_or_else(|| t().karte_fortschritt_unbekannt().to_string(), |p| t().karte_fortschritt(p))
}

pub fn data(spots: &[Spot], levels: &BTreeMap<GebietId, Option<u32>>) -> String {
    let feature = |s: &Spot| {
        let icon = name(levels.get(&s.key).copied().flatten());
        json!({"type": "Feature", "properties": {"key": s.key.as_str(), "rank": s.rank, "from": s.from, "icon": icon}, "geometry": {"type": "Point", "coordinates": s.at}})
    };
    layers::collection(spots.iter().map(feature).collect())
}

/// One Gebiet is further now: only its sign goes to the map.
pub fn change(map: &MlMap, key: &GebietId, percent: Option<u32>) {
    fm_diag::count("map.sign", 1);
    bridge::set_property(map, SIGNS, key.as_str(), "icon", &name(percent));
}

/// Where in a Gebiet its sign has the most room to both sides: on the widest line across it, near its middle rather than at an end. And how wide the
/// Gebiet is there (degrees).
fn middle(ring: &[[f64; 2]]) -> ([f64; 2], f64) {
    const LINES: i32 = 15;
    let (south, north) = ring.iter().fold((f64::MAX, f64::MIN), |(s, n), p| (s.min(p[1]), n.max(p[1])));
    let mut best = (f64::MIN, ring.first().copied().unwrap_or_default(), 0.0);
    for i in 1..=LINES {
        let up = f64::from(i) / f64::from(LINES + 1);
        let y = south + (north - south) * up;
        let mut cuts: Vec<f64> = (0..ring.len())
            .map(|i| (ring[i], ring[(i + 1) % ring.len()]))
            .filter(|(a, b)| (a[1] > y) != (b[1] > y))
            .map(|(a, b)| a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
            .collect();
        cuts.sort_by(f64::total_cmp);
        for inside in cuts.chunks_exact(2) {
            let room = (inside[1] - inside[0]) * (1.0 - (up - 0.5).abs());
            if room > best.0 {
                best = (room, [(inside[0] + inside[1]) / 2.0, y], inside[1] - inside[0]);
            }
        }
    }
    (best.1, best.2)
}

/// The pictures the map has, by name (a new style has none).
#[derive(Default)]
pub struct Drawn(HashSet<String>);

impl Drawn {
    /// Have the picture for this percent there.
    pub fn draw(&mut self, map: &MlMap, percent: Option<u32>, c: &Colors) {
        let name = name(percent);
        if !self.0.contains(&name) && picture(map, &name, &words(percent), c).is_some() {
            self.0.insert(name);
        }
    }
}

fn picture(map: &MlMap, name: &str, words: &str, c: &Colors) -> Option<()> {
    let window = web_sys::window()?;
    let ratio = window.device_pixel_ratio().clamp(1.0, 2.0);
    let canvas: HtmlCanvasElement = window.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
    let g: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    let family = window.get_computed_style(&bridge::canvas(map)).ok()??.get_property_value("font-family").ok()?;
    let font = format!("700 {LETTERS}px {family}");
    g.set_font(&font);
    let width = (g.measure_text(words).ok()?.width() + 2.0 * BESIDE).ceil();
    // (a canvas given a size forgets its font)
    canvas.set_width((width * ratio).round() as u32);
    canvas.set_height((HEIGHT * ratio).round() as u32);
    g.scale(ratio, ratio).ok()?;
    let r = HEIGHT / 2.0;
    g.begin_path();
    for (x, from) in [(r, 0.5), (width - r, 1.5)] {
        let from = from * std::f64::consts::PI;
        g.arc(x, r, r - 0.5, from, from + std::f64::consts::PI).ok()?;
    }
    g.close_path();
    g.set_fill_style_str(c.sign);
    g.fill();
    g.set_stroke_style_str(c.sign_edge);
    g.stroke();
    g.set_font(&font);
    g.set_fill_style_str(c.sign_text);
    g.set_text_align("center");
    g.set_text_baseline("middle");
    g.fill_text(words, width / 2.0, r + 0.5).ok()?;
    let image = g.get_image_data(0.0, 0.0, f64::from(canvas.width()), f64::from(canvas.height())).ok()?;
    bridge::set_image(map, name, &image, ratio);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_stands_in_the_middle_and_never_outside() {
        let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
        assert!(near(middle(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0], [0.0, 0.0]]).0, [2.0, 1.0]));
        // a U: its middle is the gap, the bottom has the most room
        let u = [[0.0, 0.0], [10.0, 0.0], [10.0, 9.0], [8.0, 9.0], [8.0, 3.0], [2.0, 3.0], [2.0, 9.0], [0.0, 9.0], [0.0, 0.0]];
        let (at, width) = middle(&u);
        assert!(fm_field::geo::contains(&u, at) && at[0] == 5.0 && width == 10.0, "{at:?}");
        assert_eq!(middle(&[]).0, [0.0, 0.0]);
    }

    #[test]
    fn a_sign_waits_until_its_gebiet_is_about_as_wide() {
        // 0.0116°: a Gebiet of 810 m in Germany, 52 px wide at zoom 11.6
        let side = |d: f64| vec![[0.0, 0.0], [d, 0.0], [d, d], [0.0, d], [0.0, 0.0]];
        let from = |d: f64| Spot::of(GebietId::new("a"), &side(d), 0).from;
        assert_eq!((from(0.0116), from(0.0232), from(0.0029)), (11, 10, 13));
    }

    #[test]
    fn what_is_not_known_is_said_and_is_not_nothing_done() {
        assert_eq!((words(Some(0)), words(Some(42)), words(None)), ("0 %".into(), "42 %".into(), "? %".into()));
        let spot = |key: &str| Spot { key: GebietId::new(key), at: [1.0, 2.0], rank: 0, from: 0 };
        let levels = [(GebietId::new("a"), Some(0)), (GebietId::new("b"), None)].into();
        let v: Value = serde_json::from_str(&data(&[spot("a"), spot("b"), spot("c")], &levels)).unwrap();
        let icons: Vec<&str> = v["features"].as_array().unwrap().iter().map(|f| f["properties"]["icon"].as_str().unwrap()).collect();
        assert_eq!(icons, ["fm-sign-0", "fm-sign-unknown", "fm-sign-unknown"]);
    }
}
