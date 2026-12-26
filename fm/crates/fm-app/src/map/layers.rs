//! What the map draws, as MapLibre JSON: the style, our sources and layers, and the data of each source. Pure, tested without a browser.
//!
//! A tile says the status (`s`: 0 open … 3 not deliverable) each house had when it was made; what changed since is feature-state by
//! number, so a mark repaints one house and makes no tile again. While a Gebiet is shown in the colours of its Läufe, `l` stands in place of the
//! status ([`lauf_code`]).
use super::{areas, signs};
use crate::model::lauffarben::FARBEN;
use fm_domain::Status;
use fm_field::Field;
use serde_json::{json, Value};

pub const AREAS: &str = "fm-areas";
/// How far each Gebiet is, as a sign in it (`signs.rs`).
pub const SIGNS: &str = "fm-signs";
pub const BASE: &str = "fm-base";
/// The houses and street pieces of the Gebiet worked in, as tiles from the background thread (`fm-tiles`).
pub const FIELD: &str = "fm-field";
/// The street pieces of a Strecke being put together, or under a stroke of Wischen: only these, so that showing them costs nothing while
/// there are none. (As a flag on every piece they were all drawn a second time, unseen.)
pub const HINT: &str = "fm-hint";
/// The Sondermarker of the Gebiet worked in (P8).
pub const PINS: &str = "fm-pins";
pub const INK: &str = "fm-ink";
/// Where the device is.
pub const ME: &str = "fm-me";
/// The layer of the street pieces, which leaves out the bare ones on request ([`street_filter`]).
pub const STREETS_LINE: &str = "streets-line";

/// The colours of the map in one scheme. Status colours are those of the interface (style/00-tokens.css).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub ground: &'static str,
    pub block: &'static str,
    pub street: &'static str,
    pub casing: &'static str,
    pub open: &'static str,
    pub done: &'static str,
    pub later: &'static str,
    pub nope: &'static str,
    /// The colours of the Läufe: the neutral one, then one each.
    pub laeufe: [&'static str; 1 + FARBEN],
    pub ink: &'static str,
    pub halo: &'static str,
    /// The device's own position.
    pub me: &'static str,
    /// What is written on a Gebiet, and the glow of the ground around it.
    pub sign_text: &'static str,
    pub sign: &'static str,
}

pub const LIGHT: Colors = Colors {
    ground: "#e9efec",
    block: "#dde5e1",
    street: "#ffffff",
    casing: "#c9d2ce",
    open: "#8a9590",
    done: "#2a7d3b",
    later: "#c58a00",
    nope: "#c4352c",
    laeufe: ["#4a5551", "#1244d0", "#b77114", "#2b8fb4", "#ed3b87", "#a361fb", "#881f92"],
    ink: "#006b56",
    halo: "#ffffff",
    me: "#1a6dff",
    sign: "#ffffff",
    sign_text: "#171d1b",
};

pub const DARK: Colors = Colors {
    ground: "#101614",
    block: "#18201d",
    street: "#2c3532",
    casing: "#0a0f0d",
    open: "#6f7b76",
    done: "#6fcf7e",
    later: "#f1c04c",
    nope: "#ff8a80",
    laeufe: ["#c3cdc8", "#285fec", "#a9531e", "#3babc5", "#f95e7c", "#af7afe", "#c02ca7"],
    ink: "#84d6bd",
    halo: "#0f1513",
    me: "#7aa7ff",
    sign: "#1b211f",
    sign_text: "#ffffff",
};

/// The colours of the Gruppen: twelve to choose from by sight, then twenty hues every 18° for a colour of one's own (U7: a colour field picks
/// the nearest of them). `fm_domain::limits::COLORS` (32) is how many there may be.
pub const GRUPPE_COLORS: [&str; 32] = [
    "#4f7cff", "#e8590c", "#12a37f", "#c2255c", "#7048e8", "#d9a400", "#1098ad", "#a35d2b", "#5c940d", "#e64980", "#3b5bdb", "#868e96", "#ba2c2c", "#ba562c",
    "#ba812c", "#baac2c", "#9dba2c", "#73ba2c", "#48ba2c", "#2cba3a", "#2cba65", "#2cba8f", "#2cbaba", "#2c8fba", "#2c65ba", "#2c3aba", "#482cba", "#732cba",
    "#9d2cba", "#ba2cac", "#ba2c81", "#ba2c56",
];

/// The first of the hues of one's own, and how far apart they are (degrees).
pub const OWN_COLORS_FROM: u8 = 12;

/// The colour of one's own nearest to a hue (0..360).
pub fn own_color(hue: u16) -> u8 {
    OWN_COLORS_FROM + ((u32::from(hue % 360) + 9) / 18 % 20) as u8
}

#[cfg(test)]
mod colors {
    #[test]
    fn every_gruppe_colour_is_allowed_and_a_hue_finds_its_nearest() {
        assert_eq!(super::GRUPPE_COLORS.len(), usize::from(fm_domain::limits::COLORS));
        assert_eq!(super::own_color(0), 12);
        assert_eq!(super::own_color(17), 13);
        assert_eq!(super::own_color(359), 12);
        assert_eq!(super::own_color(200), 23);
    }
}

/// The ring of a house with a hint or note on it (P8): violet, apart from every status colour.
pub const NOTE: &str = "#8e44ec";

pub fn gruppe_color(index: u8) -> &'static str {
    GRUPPE_COLORS[usize::from(index) % GRUPPE_COLORS.len()]
}

pub fn status_code(status: Status) -> u8 {
    status.index() as u8
}

/// Not settled, where the colours of the Läufe are shown. (Apart from the codes of the statuses: both stand in one expression.)
const UNSETTLED: u8 = 10;

/// What the map is told of a house in the colours of the Läufe: its colour ([`crate::model::lauffarben`]), or that nothing is settled there.
pub fn lauf_code(farbe: Option<u8>) -> u8 {
    farbe.map_or(UNSETTLED, |f| UNSETTLED + 1 + f)
}

/// The status, or the code of the Lauf in its place.
fn shown() -> Value {
    json!(["coalesce", ["feature-state", "l"], ["feature-state", "s"], ["get", "s"], 0])
}

fn by_shown(c: &Colors) -> Value {
    let mut colours = vec![json!("match"), shown(), json!(1), json!(c.done), json!(2), json!(c.later), json!(3), json!(c.nope)];
    colours.extend(c.laeufe.iter().zip(0..).flat_map(|(colour, f)| [json!(lauf_code(Some(f))), json!(colour)]));
    colours.push(json!(c.open));
    Value::Array(colours)
}

/// Pale where nothing is settled yet.
fn strength(open: f64, settled: f64) -> Value {
    json!(["match", shown(), [0, UNSETTLED], open, settled])
}

fn flag(name: &str) -> Value {
    json!(["boolean", ["feature-state", name], false])
}

fn empty() -> Value {
    json!({"type": "geojson", "data": {"type": "FeatureCollection", "features": []}, "promoteId": "key"})
}

/// The style the map starts from: nothing but the ground. Our layers are added on `style.load`; in the real Aktion the street map is laid
/// under them when it comes (`basemap.rs`). The try-out draws its own made-up streets: a real map would show places that are not there.
pub fn style(c: &Colors) -> String {
    json!({"version": 8, "sources": {}, "layers": [{"id": "ground", "type": "background", "paint": {"background-color": c.ground}}]}).to_string()
}

/// Tiles made on the device when they come into view (js/map.js has the address answered by the background thread).
fn field() -> Value {
    json!({"type": "vector", "tiles": ["fm://{z}/{x}/{y}"], "minzoom": fm_tiles::FIRST_ZOOM, "maxzoom": fm_tiles::LAST_ZOOM})
}

/// Which street pieces are drawn: all, or (P10) those houses belong to.
pub fn street_filter(houses_only: bool) -> String {
    if houses_only { json!(["!", ["has", "bare"]]) } else { Value::Null }.to_string()
}

pub fn sources() -> Vec<(&'static str, Value)> {
    vec![(BASE, empty()), (AREAS, empty()), (SIGNS, empty()), (FIELD, field()), (HINT, empty()), (PINS, empty()), (INK, empty()), (ME, empty())]
}

/// From here on a street piece is wide enough for its round ends to be seen. Further out they are left away: they are two thirds of what the
/// graphics chip has to draw for a piece of ten metres.
const ROUND_FROM: f64 = 17.0;

pub fn layers(c: &Colors) -> Vec<Value> {
    let width = |a: f64, b: f64| json!(["interpolate", ["exponential", 1.6], ["zoom"], 13, a, 19, b]);
    vec![
        json!({"id": "base-casing", "type": "line", "source": BASE, "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": c.casing, "line-width": width(2.5, 26.0)}}),
        json!({"id": "base-line", "type": "line", "source": BASE, "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": c.street, "line-width": width(1.5, 22.0)}}),
        areas::fill(c),
        areas::line(),
        json!({"id": STREETS_LINE, "type": "line", "source": FIELD, "source-layer": fm_tiles::STREETS, "minzoom": fm_tiles::STREETS_FROM,
            "layout": {"line-cap": ["step", ["zoom"], "butt", ROUND_FROM, "round"], "line-join": ["step", ["zoom"], "miter", ROUND_FROM, "round"]},
            "paint": {"line-color": by_shown(c), "line-opacity": strength(0.35, 0.8),
                "line-width": width(1.0, 8.0)}}),
        // the pieces of a Strecke being put together, wide in ink under nothing else
        json!({"id": "streets-hint", "type": "line", "source": HINT, "minzoom": 13, "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": c.ink, "line-opacity": 0.5, "line-width": width(3.0, 16.0)}}),
        json!({"id": "dots", "type": "circle", "source": FIELD, "source-layer": fm_tiles::DOTS, "maxzoom": fm_tiles::RINGS_FROM,
            // (what no Lauf settled yet steps back behind their colours)
            "paint": {"circle-color": by_shown(c), "circle-opacity": ["match", shown(), UNSETTLED, 0.45, 1], "circle-radius": ["interpolate", ["linear"], ["zoom"], 12, 1.5, 16, 5],
                "circle-stroke-width": ["case", flag("sel"), 2.5, flag("hint"), 1.5, flag("note"), 1.5, 0],
                "circle-stroke-color": ["case", ["all", flag("note"), ["!", flag("sel")], ["!", flag("hint")]], NOTE, c.ink]}}),
        json!({"id": "houses-fill", "type": "fill", "source": FIELD, "source-layer": fm_tiles::HOUSES, "minzoom": fm_tiles::RINGS_FROM,
            // its own edge would be drawn a second time under the line of `houses-line`
            "paint": {"fill-antialias": false, "fill-color": by_shown(c), "fill-opacity": strength(0.45, 0.92)}}),
        json!({"id": "houses-line", "type": "line", "source": FIELD, "source-layer": fm_tiles::HOUSES, "minzoom": fm_tiles::RINGS_FROM,
            "paint": {"line-color": ["case", ["any", flag("sel"), flag("hint")], c.ink, flag("note"), NOTE, c.halo], "line-width": ["case", flag("sel"), 3.5, ["case", flag("hint"), 2.5, flag("note"), 2.5, 1]]}}),
        signs::layer(c),
        json!({"id": "pins", "type": "circle", "source": PINS,
            "paint": {"circle-color": ["get", "color"], "circle-radius": ["interpolate", ["linear"], ["zoom"], 13, 5, 18, 9],
                "circle-stroke-color": c.halo, "circle-stroke-width": 2.5}}),
        json!({"id": "ink-fill", "type": "fill", "source": INK, "filter": ["==", ["geometry-type"], "Polygon"],
            "paint": {"fill-color": c.ink, "fill-opacity": 0.12}}),
        json!({"id": "ink-line", "type": "line", "source": INK, "filter": ["!=", ["geometry-type"], "Point"], "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": c.ink, "line-width": 4, "line-opacity": 0.85}}),
        json!({"id": "ink-points", "type": "circle", "source": INK, "filter": ["==", ["geometry-type"], "Point"],
            "paint": {"circle-color": c.halo, "circle-radius": ["case", ["==", ["get", "first"], 1], 9, 6], "circle-stroke-color": c.ink, "circle-stroke-width": 3}}),
        // the device, over everything: a blue no status uses, the circle of how far off it may be, a ring that keeps it apart
        json!({"id": "me-accuracy", "type": "fill", "source": ME, "filter": ["==", ["geometry-type"], "Polygon"],
            "paint": {"fill-color": c.me, "fill-opacity": 0.14}}),
        json!({"id": "me-accuracy-line", "type": "line", "source": ME, "filter": ["==", ["geometry-type"], "Polygon"],
            "paint": {"line-color": c.me, "line-opacity": 0.4, "line-width": 1}}),
        json!({"id": "me-dot", "type": "circle", "source": ME, "filter": ["==", ["geometry-type"], "Point"],
            "paint": {"circle-color": c.me, "circle-radius": 7.5, "circle-stroke-color": c.halo, "circle-stroke-width": 3,
                "circle-pitch-alignment": "map"}}),
    ]
}

/// The device's position and the circle of how far off it may be (nothing when it is not shown).
pub fn me(fix: Option<crate::app::locate::Fix>) -> String {
    let Some(fix) = fix else { return collection(vec![]) };
    let ring = crate::app::locate::circle(fix.at, fix.accuracy.clamp(3.0, 2_000.0));
    collection(vec![
        json!({"type": "Feature", "properties": {}, "geometry": {"type": "Polygon", "coordinates": [ring]}}),
        json!({"type": "Feature", "properties": {}, "geometry": {"type": "Point", "coordinates": fix.at}}),
    ])
}

pub(super) fn collection(features: Vec<Value>) -> String {
    json!({"type": "FeatureCollection", "features": features}).to_string()
}

/// Some street pieces of a field, each by its place in it: those `lit` says.
pub fn way(field: &Field, lit: impl Fn(&fm_domain::Key) -> bool) -> String {
    let piece =
        |(i, s): (usize, &fm_field::Street)| json!({"type": "Feature", "properties": {"key": i}, "geometry": {"type": "LineString", "coordinates": s.line}});
    collection(field.streets.iter().enumerate().filter(|(_, s)| lit(&s.key)).map(piece).collect())
}

/// Plain lines (the base map of the try-out mode).
pub fn lines(lines: &[Vec<[f64; 2]>]) -> String {
    collection(lines.iter().map(|l| json!({"type": "Feature", "properties": {}, "geometry": {"type": "LineString", "coordinates": l}})).collect())
}

/// A stroke or a drawing in progress: the line (closed into a shape when `closed`), and the points when `points`.
pub fn ink(line: &[[f64; 2]], closed: bool, points: bool) -> String {
    let mut features = Vec::new();
    if line.len() >= 3 && closed {
        let mut ring = line.to_vec();
        ring.push(line[0]);
        features.push(json!({"type": "Feature", "properties": {}, "geometry": {"type": "Polygon", "coordinates": [ring]}}));
    } else if line.len() >= 2 {
        features.push(json!({"type": "Feature", "properties": {}, "geometry": {"type": "LineString", "coordinates": line}}));
    }
    if points {
        for (i, p) in line.iter().enumerate() {
            features.push(json!({"type": "Feature", "properties": {"first": u8::from(i == 0)}, "geometry": {"type": "Point", "coordinates": p}}));
        }
    }
    collection(features)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_draws_from_a_source_that_exists() {
        let ids: Vec<&str> = sources().iter().map(|(id, _)| *id).collect();
        for layer in layers(&LIGHT) {
            assert!(ids.contains(&layer["source"].as_str().unwrap()), "{}", layer["id"]);
        }
        let text = serde_json::to_string(&layers(&DARK)).unwrap();
        for c in [DARK.done, DARK.later, DARK.nope, DARK.open] {
            assert!(text.contains(c));
        }
    }

    #[test]
    fn what_there_is_much_of_is_drawn_once_from_layers_the_tiles_have() {
        let of_field: Vec<String> = layers(&LIGHT)
            .iter()
            .filter(|l| l["source"] == FIELD)
            .map(|l| format!("{} {}", l["source-layer"].as_str().unwrap(), l["type"].as_str().unwrap()))
            .collect();
        // (a second layer draws every one of them again, seen or not)
        assert_eq!(of_field, ["streets line", "dots circle", "houses fill", "houses line"]);
    }

    #[test]
    fn a_mark_counts_more_than_the_tile_it_came_after() {
        assert_eq!(shown(), json!(["coalesce", ["feature-state", "l"], ["feature-state", "s"], ["get", "s"], 0]));
        assert_eq!((street_filter(false).as_str(), street_filter(true).as_str()), ("null", r#"["!",["has","bare"]]"#));
    }

    #[test]
    fn a_lauf_has_the_same_colour_on_the_map_and_in_the_timeline() {
        let tokens = include_str!("../../style/00-tokens.css");
        let (light, dark) = tokens.split_once(":root[data-theme=\"dark\"] {").unwrap();
        for (css, c) in [(light, &LIGHT), (dark, &DARK)] {
            for (i, colour) in c.laeufe.iter().enumerate() {
                assert!(css.contains(&format!("--lauf-{i}: {colour};")), "{i} {colour}");
                assert!(by_shown(c).to_string().contains(&format!("{},\"{colour}\"", lauf_code(Some(i as u8)))));
            }
        }
        assert!(!Status::ALL.map(status_code).contains(&lauf_code(None)));
    }

    #[test]
    fn the_status_codes_are_the_order_of_the_statuses() {
        assert_eq!(Status::ALL.map(status_code), [0, 1, 2, 3]);
        assert_eq!(gruppe_color(32), gruppe_color(0), "the colours begin again after the 32 the rules allow");
    }

    #[test]
    fn ink_closes_a_loop_only_when_asked_and_only_with_three_points() {
        let pts = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        let closed: Value = serde_json::from_str(&ink(&pts, true, false)).unwrap();
        assert_eq!(closed["features"][0]["geometry"]["type"], "Polygon");
        assert_eq!(closed["features"][0]["geometry"]["coordinates"][0].as_array().unwrap().len(), 4);
        let two: Value = serde_json::from_str(&ink(&pts[..2], true, true)).unwrap();
        assert_eq!(two["features"][0]["geometry"]["type"], "LineString");
        assert_eq!(two["features"].as_array().unwrap().len(), 3);
        let none: Value = serde_json::from_str(&ink(&[], false, true)).unwrap();
        assert!(none["features"].as_array().unwrap().is_empty());
    }
}
