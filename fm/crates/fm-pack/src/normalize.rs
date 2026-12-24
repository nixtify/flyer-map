//! An Overpass answer cleaned up into the raw pack: roads, closed building rings, address nodes. Bad elements are counted, never thrown on,
//! never silently kept; only an answer that is not an element list (or an element JavaScript could not even walk) fails.
use crate::{gather::Gather, plan::LngLat, relation::Member};
use serde::{Serialize, Serializer};
use serde_json::Value;

/// A number as `JSON.stringify` writes it (whole numbers without `.0`), so both sides compare equal after parsing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JsNum(pub f64);

impl Serialize for JsNum {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.0.fract() == 0.0 && self.0.abs() < 9_007_199_254_740_992.0 {
            s.serialize_i64(self.0 as i64)
        } else {
            s.serialize_f64(self.0)
        }
    }
}

fn js_points<S: Serializer>(points: &[LngLat], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(points.iter().map(|p| [JsNum(p[0]), JsNum(p[1])]))
}
fn js_rings<S: Serializer>(rings: &[Vec<LngLat>], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(rings.iter().map(|r| r.iter().map(|p| [JsNum(p[0]), JsNum(p[1])]).collect::<Vec<_>>()))
}
fn js_point<S: Serializer>(p: &LngLat, s: S) -> Result<S::Ok, S::Error> {
    [JsNum(p[0]), JsNum(p[1])].serialize(s)
}
fn js_tags<S: Serializer>(tags: &[(String, String)], s: S) -> Result<S::Ok, S::Error> {
    s.collect_map(tags.iter().map(|(k, v)| (k, v)))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Way {
    pub id: JsNum,
    #[serde(serialize_with = "js_tags")]
    pub tags: Vec<(String, String)>,
    #[serde(serialize_with = "js_points")]
    pub coords: Vec<LngLat>,
    /// The node ids as Overpass sent them, when there is one per point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nodes: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Building {
    pub id: JsNum,
    #[serde(serialize_with = "js_tags")]
    pub tags: Vec<(String, String)>,
    #[serde(serialize_with = "js_points")]
    pub ring: Vec<LngLat>,
    /// The courtyards of the building, closed rings.
    #[serde(serialize_with = "js_rings", skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<LngLat>>,
    /// Drawn as a relation (several ways make its outline): its id counts among the relations, not among the ways.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub relation: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Address {
    pub id: JsNum,
    #[serde(serialize_with = "js_tags")]
    pub tags: Vec<(String, String)>,
    #[serde(serialize_with = "js_point")]
    pub point: LngLat,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct RawOsm {
    pub ways: Vec<Way>,
    pub buildings: Vec<Building>,
    pub addresses: Vec<Address>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PackStats {
    pub elements: usize,
    pub ways: usize,
    pub buildings: usize,
    pub addresses: usize,
    #[serde(serialize_with = "js_dropped")]
    pub dropped: Vec<(&'static str, usize)>,
}

fn js_dropped<S: Serializer>(dropped: &[(&'static str, usize)], s: S) -> Result<S::Ok, S::Error> {
    s.collect_map(dropped.iter().map(|(k, v)| (k, v)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NormalizeError {
    /// No `elements` list.
    NotElements,
    /// An element whose geometry is not a list (the TypeScript side throws there).
    BadGeometry,
}

/// JavaScript's `Number(value)`; `None` for a missing value (`undefined` → NaN).
fn number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => number_text(s),
        Some(Value::Array(items)) => match items.as_slice() {
            [] => 0.0,
            [Value::Number(n)] => n.as_f64().unwrap_or(f64::NAN),
            [Value::String(s)] => number_text(s),
            [Value::Null] => 0.0,
            _ => f64::NAN,
        },
        Some(Value::Object(_)) => f64::NAN,
    }
}

fn number_text(text: &str) -> f64 {
    let t = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = t.strip_prefix(prefix) {
            return u64::from_str_radix(digits, radix).map_or(f64::NAN, |v| v as f64);
        }
    }
    let (sign, body) = match t.as_bytes()[0] {
        b'-' => (-1.0, &t[1..]),
        b'+' => (1.0, &t[1..]),
        _ => (1.0, t),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')) {
        return f64::NAN;
    }
    body.parse::<f64>().map_or(f64::NAN, |v| sign * v)
}

/// `Object.entries(raw ?? {})`, keeping the string values.
fn tags_of(raw: Option<&Value>) -> Vec<(String, String)> {
    match raw {
        Some(Value::Object(map)) => map.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect(),
        Some(Value::Array(items)) => items.iter().enumerate().filter_map(|(i, v)| v.as_str().map(|v| (i.to_string(), v.to_string()))).collect(),
        Some(Value::String(s)) => s.chars().enumerate().map(|(i, c)| (i.to_string(), c.to_string())).collect(),
        _ => Vec::new(),
    }
}

fn point_of(g: &Value) -> LngLat {
    match g {
        Value::Object(o) => [number(o.get("lon")), number(o.get("lat"))],
        _ => [f64::NAN, f64::NAN],
    }
}

/// The ways a relation is made of. One without its geometry is no part of any outline.
fn members_of(element: &Value) -> Vec<Member> {
    let members = element.get("members").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    members
        .iter()
        .filter(|m| m.get("type").and_then(Value::as_str) == Some("way"))
        .filter_map(|m| {
            let line = m.get("geometry")?.as_array()?.iter().map(point_of).collect();
            Some(Member { way: number(m.get("ref")), inner: m.get("role").and_then(Value::as_str) == Some("inner"), line })
        })
        .collect()
}

pub fn normalize(response: &Value) -> Result<(RawOsm, PackStats), NormalizeError> {
    let Some(elements) = response.get("elements").and_then(Value::as_array).filter(|_| response.is_object()) else { return Err(NormalizeError::NotElements) };
    let mut gather = Gather::default();
    for element in elements {
        let Some(id) = element.as_object().and_then(|o| o.get("id")).and_then(Value::as_f64) else {
            gather.drop("no_id");
            continue;
        };
        let tags = tags_of(element.get("tags"));
        match element.get("type").and_then(Value::as_str) {
            Some("node") => gather.node(id, tags, [number(element.get("lon")), number(element.get("lat"))]),
            Some("way") => {
                let coords: Vec<LngLat> = match element.get("geometry") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(points)) => points.iter().map(point_of).collect(),
                    Some(_) => return Err(NormalizeError::BadGeometry),
                };
                let nodes = match element.get("nodes") {
                    Some(n @ Value::Array(items)) if items.len() == coords.len() => Some(n.clone()),
                    Some(n @ Value::String(s)) if s.encode_utf16().count() == coords.len() => Some(n.clone()),
                    _ => None,
                };
                gather.way(id, tags, coords, nodes);
            }
            Some("relation") => gather.relation(id, tags, members_of(element)),
            _ => {}
        }
    }
    let (raw, mut stats) = gather.finish();
    stats.elements = elements.len();
    Ok((raw, stats))
}
