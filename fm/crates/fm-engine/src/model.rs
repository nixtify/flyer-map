//! Wire types (camelCase JSON, as the TypeScript engine of v5 had them).
use crate::geo::point_in_ring;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type LngLat = [f64; 2];
pub type Tags = FxHashMap<String, String>;

#[derive(Deserialize)]
pub struct RawWay {
    pub id: i64,
    #[serde(default)]
    pub tags: Tags,
    pub coords: Vec<LngLat>,
    #[serde(default)]
    pub nodes: Option<Vec<i64>>,
}

#[derive(Deserialize)]
pub struct RawBuilding {
    pub id: i64,
    #[serde(default)]
    pub tags: Tags,
    pub ring: Vec<LngLat>,
    /// The courtyards: closed rings inside `ring` that are not part of the building.
    #[serde(default)]
    pub holes: Vec<Vec<LngLat>>,
    /// Drawn as a relation: the id is that of the relation.
    #[serde(default)]
    pub relation: bool,
}

impl RawBuilding {
    pub fn in_hole(&self, p: LngLat) -> bool {
        self.holes.iter().any(|hole| point_in_ring(p, hole))
    }
    /// Does `p` lie in the building itself, not in one of its courtyards?
    pub fn holds(&self, p: LngLat) -> bool {
        point_in_ring(p, &self.ring) && !self.in_hole(p)
    }
}

#[derive(Deserialize)]
pub struct RawAddressNode {
    pub id: i64,
    #[serde(default)]
    pub tags: Tags,
    pub point: LngLat,
}

#[derive(Deserialize)]
pub struct RawOsm {
    pub ways: Vec<RawWay>,
    pub buildings: Vec<RawBuilding>,
    pub addresses: Vec<RawAddressNode>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum RoadClass {
    Street,
    Access,
    Connector,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub id: String,
    pub group: String,
    pub chunk: u32,
    pub chunks: u32,
    pub way_id: i64,
    pub name: Option<String>,
    #[serde(rename = "ref")]
    pub reference: Option<String>,
    pub highway: String,
    pub cls: RoadClass,
    pub coords: Vec<LngLat>,
    pub length: f64,
    pub from: String,
    pub to: String,
    pub house_count: u32,
    pub visible: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    #[serde(rename = "building")]
    Building,
    #[serde(rename = "address-node")]
    AddressNode,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Evidence {
    #[serde(rename = "address")]
    Address,
    #[serde(rename = "residential-type")]
    ResidentialType,
    #[serde(rename = "address-node")]
    AddressNode,
}

/// One address: the street it names, when it names one, and the number.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Address {
    pub street: Option<String>,
    pub number: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct House {
    pub id: String,
    pub osm_id: i64,
    pub source: Source,
    pub number: Option<String>,
    pub street: Option<String>,
    /// Further addresses inside the building (an entrance each, or the other street of a corner house), beside `street` and `number`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<Address>,
    pub ring: Vec<LngLat>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<LngLat>>,
    pub center: LngLat,
    pub parent: Option<String>,
    pub measure: Option<f64>,
    /// A house on a footway/path whose address names a street nearby: that street's nearest piece. Marking the street takes the house along; the path itself stays a path.
    pub street_parent: Option<String>,
    pub evidence: Evidence,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub engine_version: String,
    pub ways_in: usize,
    pub ways_excluded: BTreeMap<String, u32>,
    pub segments: usize,
    pub visible_segments: usize,
    pub promoted_by_houses: u32,
    pub kept_from_paths: u32,
    pub linked_from_paths: u32,
    pub hidden_connectors: u32,
    pub buildings_in: usize,
    pub houses_out: usize,
    pub buildings_skipped: BTreeMap<String, u32>,
    pub orphan_houses: u32,
}

#[derive(Serialize, Deserialize)]
pub struct Network {
    pub segments: Vec<Segment>,
    pub houses: Vec<House>,
    pub diagnostics: Diagnostics,
}

/// What the app keeps on the main thread: everything except coordinates (those stay in Rust / in tiles).
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SlimSegment {
    pub id: String,
    pub group: String,
    pub chunk: u32,
    pub chunks: u32,
    pub way_id: i64,
    pub name: Option<String>,
    #[serde(rename = "ref")]
    pub reference: Option<String>,
    pub highway: String,
    pub cls: RoadClass,
    pub length: f64,
    pub from: String,
    pub to: String,
    pub house_count: u32,
    pub visible: bool,
    pub mid: LngLat,
    pub start: LngLat,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SlimHouse {
    pub id: String,
    pub osm_id: i64,
    pub source: Source,
    pub number: Option<String>,
    pub street: Option<String>,
    pub center: LngLat,
    pub parent: Option<String>,
    pub measure: Option<f64>,
    pub street_parent: Option<String>,
    pub evidence: Evidence,
}

#[derive(Serialize)]
pub struct SlimNetwork {
    pub segments: Vec<SlimSegment>,
    pub houses: Vec<SlimHouse>,
    pub diagnostics: Diagnostics,
}
