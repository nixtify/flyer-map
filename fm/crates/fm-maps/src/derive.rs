//! From the raw data of a cell to its piece: the Overpass answer cleaned up (`fm_pack::normalize`), the network derived and cut to the
//! cell (`fm_engine`), and turned into houses and street pieces with keys the server accepts.
use crate::piece::{Piece, PieceHouse, PieceStreet};
use fm_domain::{map::CellId, Key};
use fm_field::Address;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The derivation, as named in a pin: the engine's own version and this crate's way of using it.
pub const ENGINE: &str = "engine-v5.7/maps-2";
/// Raw data is fetched this far around a cell, so that the streets of houses near its edge are there to be found.
const MARGIN_M: f64 = 160.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapError {
    /// The answer of the source is not a list of elements.
    Source,
    /// The engine could not read what the clean-up made (a fault of ours).
    Engine(String),
    /// Loaded bytes are not what their name says.
    NotItsName,
    Unreadable,
    Format(u8),
}

/// `[south, west, north, east]`: what is asked of the source for a cell.
pub fn fetch_box(cell: CellId) -> [f64; 4] {
    let [w, s, e, n] = cell.bounds();
    fm_pack::padded_bbox(&[[w, s], [e, n]], MARGIN_M)
}

/// The Overpass query for a cell.
pub fn overpass_query(cell: CellId) -> String {
    fm_pack::overpass_query(&fetch_box(cell))
}

/// Derive the piece of `cell` from an Overpass answer for [`fetch_box`].
pub fn derive(answer: &serde_json::Value, cell: CellId) -> Result<Piece, MapError> {
    let (raw, _stats) = fm_pack::normalize(answer).map_err(|_| MapError::Source)?;
    Ok(pieces(&raw)?.remove(&cell).unwrap_or_else(|| Piece::empty(cell)))
}

/// Derive everything the raw data holds, cut into the pieces of its cells; a cell at the edge of the data has only a part of its own. The
/// engine takes the source in the order of its ids and breaks every tie by an id, so the order of the source never shows. A piece holds the
/// houses whose centre lies in its cell, the street pieces that start in it, and every street piece one of its houses belongs to wherever
/// that starts: a Gebiet that pins only this cell still knows the street of each of its houses. Houses are never in two pieces; such a
/// street piece may be, and counts once when they are put together.
pub fn pieces(raw: &fm_pack::RawOsm) -> Result<BTreeMap<CellId, Piece>, MapError> {
    let json = serde_json::to_vec(raw).map_err(|e| MapError::Engine(e.to_string()))?;
    let raw = fm_engine::parse_raw(&json).map_err(MapError::Engine)?;
    drop(json);
    let network = fm_engine::derive_parsed(&raw);
    let mut out: BTreeMap<CellId, Piece> = BTreeMap::new();
    let mut needed: HashMap<Key, BTreeSet<CellId>> = HashMap::new();
    for h in network.houses {
        let key = Key::house(&h.id);
        if !key.is_wire_valid() {
            continue;
        }
        let cell = CellId::of(h.center);
        let street = h.parent.as_ref().or(h.street_parent.as_ref()).map(|id| Key::segment(id)).filter(Key::is_wire_valid);
        if let Some(street) = &street {
            needed.entry(street.clone()).or_default().insert(cell);
        }
        let more = h.more.into_iter().map(|a| Address { street: a.street.filter(|s| h.street.as_ref() != Some(s)), number: a.number }).collect();
        let house = PieceHouse { key, at: h.center, ring: h.ring, holes: h.holes, street, number: h.number.unwrap_or_default(), addr: h.street, more };
        out.entry(cell).or_insert_with(|| Piece::empty(cell)).houses.push(house);
    }
    for seg in network.segments {
        let key = Key::segment(&seg.id);
        if !key.is_wire_valid() {
            continue;
        }
        let mut cells = needed.remove(&key).unwrap_or_default();
        cells.extend(seg.coords.first().filter(|_| seg.visible).map(|p| CellId::of(*p)));
        let street = PieceStreet { key, name: seg.name.unwrap_or_default(), line: seg.coords, path: seg.cls != fm_engine::model::RoadClass::Street };
        for cell in cells {
            out.entry(cell).or_insert_with(|| Piece::empty(cell)).streets.push(street.clone());
        }
    }
    Ok(out)
}
