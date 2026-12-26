//! What stands on the Gebiete: how far each is, in percent, and from nearer its name over it. Written like the places of a street map, in words on
//! the ground with a glow of it around them, in the middle of the Gebiet and growing with the map. The letters are those of the street map; where
//! there is none, or no network, the map draws them itself in the font of the device. Of words that would cover each other it leaves one away. The
//! green says roughly the same.
use super::{
    areas,
    bridge::{self, MlMap},
    layers::{self, Colors, SIGNS},
};
use crate::text::t;
use fm_domain::GebietId;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The letters of the street map (OpenFreeMap has these two), by which its places are written as well.
const HEAVY: &str = "Noto Sans Bold";
const PLAIN: &str = "Noto Sans Regular";
/// How large the words are at a zoom (px): as steps, between which they grow evenly.
const SIZES: [(f64, f64); 4] = [(10.0, 12.0), (13.0, 15.0), (16.0, 21.0), (19.0, 28.0)];
/// How wide "100 %" is where it first shows (px).
const PERCENT: f64 = 42.0;
/// How wide a letter of a name is on average, and how high a line, measured by the size of the words.
const LETTER: f64 = 0.58;
const HIGH: f64 = 1.15;
/// A name comes only where it leaves clear room around itself: the Gebiet is to be this much wider and higher than the words.
const ROOM: f64 = 1.5;
/// Where a name is broken into lines (letters).
const LINE: usize = 14;
/// The zoom steps at which a name may begin: further out the percent stands alone, from the last on every Gebiet has its name.
const NAMES: std::ops::RangeInclusive<i32> = 10..=18;

/// Where the words of a Gebiet stand, and their place in the order in which they find room.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub key: GebietId,
    pub name: String,
    pub at: [f64; 2],
    pub rank: usize,
    /// The first zoom step at which the percent is not wider than the Gebiet by more than half, and the first at which the name has clear room.
    pub from: i32,
    pub named: i32,
}

impl Spot {
    pub fn of(key: GebietId, name: &str, ring: &[[f64; 2]], rank: usize) -> Spot {
        let (at, width, height) = middle(ring);
        // the world is 512 px wide at zoom 0, and higher by degrees the further from the equator. Whole steps, because the map asks a filter only at
        // those: at the step before the one the percent fits in it still says something, further out it would only hide the green of the neighbours
        let px = |degrees: f64, zoom: i32| degrees * 512.0 / 360.0 * f64::from(zoom).exp2();
        let from = (PERCENT / px(width.max(1e-9), 0)).log2().floor() as i32;
        let word = name.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(0);
        let letters = name.chars().count();
        let (widest, lines) = (letters.min(LINE).max(word) as f64, letters.div_ceil(LINE) as f64 + 1.0);
        let fits = |zoom: &i32| {
            let (size, high) = (size(f64::from(*zoom)) * ROOM, height / at[1].to_radians().cos());
            px(width, *zoom) >= widest * LETTER * size && px(high, *zoom) >= lines * HIGH * size
        };
        let named = NAMES.clone().find(|zoom| *zoom >= from && fits(zoom)).unwrap_or(*NAMES.end());
        Spot { key, name: name.trim().into(), at, rank, from, named }
    }
}

/// How large the words are at a zoom (px), as the map reckons it from [`SIZES`].
fn size(zoom: f64) -> f64 {
    let step = SIZES.windows(2).find(|s| zoom <= s[1].0).unwrap_or(&SIZES[SIZES.len() - 2..]);
    let along = ((zoom - step[0].0) / (step[1].0 - step[0].0)).clamp(0.0, 1.0);
    step[0].1 + (step[1].1 - step[0].1) * along
}

pub(super) fn layer(c: &Colors) -> Value {
    let percent = json!(["format", ["get", "share"], {"text-font": ["literal", [HEAVY]]}]);
    let both = json!(["format", ["get", "name"], {"text-font": ["literal", [HEAVY]]}, "\n", {}, ["get", "share"], {"text-font": ["literal", [PLAIN]]}]);
    let mut words = vec![json!("step"), json!(["zoom"]), percent.clone()];
    for zoom in NAMES {
        words.extend([json!(zoom), json!(["case", [">=", zoom, ["get", "named"]], both, percent])]);
    }
    let mut size = vec![json!("interpolate"), json!(["linear"]), json!(["zoom"])];
    size.extend(SIZES.iter().flat_map(|(zoom, px)| [json!(zoom), json!(px)]));
    json!({"id": "signs", "type": "symbol", "source": SIGNS, "filter": [">=", ["zoom"], ["get", "from"]],
        "layout": {"text-field": words, "text-font": [HEAVY], "text-size": size, "text-max-width": LINE as f64 * 0.6, "text-line-height": HIGH,
            "text-padding": 3, "symbol-sort-key": ["get", "rank"]},
        // close in, the words of the Gebiet worked in would lie on its houses
        "paint": {"text-color": c.sign_text, "text-halo-color": c.sign, "text-halo-width": 1.8, "text-halo-blur": 0.6,
            "text-opacity": ["step", ["zoom"], 1, areas::HOUSES_FROM[1], areas::near(json!(0), json!(1))]}})
}

fn words(percent: Option<u32>) -> String {
    percent.map_or_else(|| t().karte_fortschritt_unbekannt().to_string(), |p| t().karte_fortschritt(p))
}

pub fn data(spots: &[Spot], levels: &BTreeMap<GebietId, Option<u32>>) -> String {
    let feature = |s: &Spot| {
        let share = words(levels.get(&s.key).copied().flatten());
        json!({"type": "Feature", "properties": {"key": s.key.as_str(), "rank": s.rank, "from": s.from, "named": s.named, "name": s.name, "share": share},
            "geometry": {"type": "Point", "coordinates": s.at}})
    };
    layers::collection(spots.iter().map(feature).collect())
}

/// One Gebiet is further now: only its own words go to the map.
pub fn change(map: &MlMap, key: &GebietId, percent: Option<u32>) {
    fm_diag::count("map.sign", 1);
    bridge::set_property(map, SIGNS, key.as_str(), "share", &words(percent));
}

/// Where the line on which `axis` is `v` runs through a Gebiet: from and to, on the other axis.
fn inside(ring: &[[f64; 2]], axis: usize, v: f64) -> Vec<(f64, f64)> {
    let mut cuts: Vec<f64> = (0..ring.len())
        .map(|i| (ring[i], ring[(i + 1) % ring.len()]))
        .filter(|(a, b)| (a[axis] > v) != (b[axis] > v))
        .map(|(a, b)| a[1 - axis] + (b[1 - axis] - a[1 - axis]) * (v - a[axis]) / (b[axis] - a[axis]))
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.chunks_exact(2).map(|c| (c[0], c[1])).collect()
}

/// Where in a Gebiet its sign has the most room to both sides: on the widest line across it, near its middle rather than at an end. And how wide and
/// how high the Gebiet is there (degrees).
fn middle(ring: &[[f64; 2]]) -> ([f64; 2], f64, f64) {
    const LINES: i32 = 15;
    let (south, north) = ring.iter().fold((f64::MAX, f64::MIN), |(s, n), p| (s.min(p[1]), n.max(p[1])));
    let mut best = (f64::MIN, ring.first().copied().unwrap_or_default(), 0.0);
    for i in 1..=LINES {
        let up = f64::from(i) / f64::from(LINES + 1);
        let y = south + (north - south) * up;
        for (west, east) in inside(ring, 1, y) {
            let room = (east - west) * (1.0 - (up - 0.5).abs());
            if room > best.0 {
                best = (room, [(west + east) / 2.0, y], east - west);
            }
        }
    }
    let (_, at, width) = best;
    // (the words stand on `at`: what counts is the nearer of the two edges above and below)
    let height = inside(ring, 0, at[0]).into_iter().find(|(s, n)| *s <= at[1] && at[1] <= *n).map_or(0.0, |(s, n)| 2.0 * (at[1] - s).min(n - at[1]));
    (at, width, height)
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
        let (at, width, height) = middle(&u);
        assert!(fm_field::geo::contains(&u, at) && at[0] == 5.0 && width == 10.0, "{at:?}");
        assert_eq!(height, 2.0 * at[1].min(3.0 - at[1]), "under the gap, not over all of it");
        assert_eq!(middle(&[]).0, [0.0, 0.0]);
    }

    #[test]
    fn the_percent_waits_until_its_gebiet_is_about_as_wide_and_the_name_until_it_fits() {
        // 0.0116°: a Gebiet of 810 m in Germany, 42 px wide at zoom 11.3
        let side = |d: f64| vec![[0.0, 0.0], [d, 0.0], [d, d], [0.0, d], [0.0, 0.0]];
        let of = |name: &str, d: f64| Spot::of(GebietId::new("a"), name, &side(d), 0);
        let from = |d: f64| of("Nord", d).from;
        assert_eq!((from(0.0116), from(0.0232), from(0.0029)), (11, 10, 13));
        // 34 px wide at zoom 11, 68 at 12, 135 at 13: a name that only just fits is none yet
        let named = |name: &str| of(name, 0.0116).named;
        assert_eq!((named("Nord"), named("Stadt 45"), named("Donaudampfschifffahrt")), (12, 13, 15));
        // a long name is broken into lines, so it needs no more room than its longest word or one line
        assert_eq!(named("Altstadt am alten Hafen"), named("Altstadt Hafen"));
        // a flat Gebiet has the width for a name long before it has the height
        let flat = Spot::of(GebietId::new("a"), "Nord", &[[0.0, 0.0], [0.0116, 0.0], [0.0116, 0.002], [0.0, 0.002]], 0);
        assert_eq!(flat.named, 15);
        // never before the percent, and close enough every one, however small
        assert_eq!((of("N", 0.0029).named, of("Nordstadt", 0.0001).named), (14, 18));
    }

    #[test]
    fn the_words_are_reckoned_as_large_as_the_map_draws_them() {
        assert_eq!((size(5.0), size(10.0), size(11.0), size(16.0), size(19.0), size(22.0)), (12.0, 12.0, 13.0, 21.0, 28.0, 28.0));
    }

    #[test]
    fn what_is_not_known_is_said_and_is_not_nothing_done() {
        let spot = |key: &str| Spot { key: GebietId::new(key), name: key.to_uppercase(), at: [1.0, 2.0], rank: 0, from: 0, named: 10 };
        let levels = [(GebietId::new("a"), Some(0)), (GebietId::new("b"), None)].into();
        let v: Value = serde_json::from_str(&data(&[spot("a"), spot("b"), spot("c")], &levels)).unwrap();
        let said: Vec<(&str, &str)> =
            v["features"].as_array().unwrap().iter().map(|f| (f["properties"]["name"].as_str().unwrap(), f["properties"]["share"].as_str().unwrap())).collect();
        assert_eq!(said, [("A", "0 %"), ("B", "? %"), ("C", "? %")]);
    }
}
