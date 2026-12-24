//! Pieces made before anyone needs them, a city at a time (`fm-city`), and laid out as plain files: the pieces by their name under `s/`,
//! and which cell has which under `b/`, one small file for a square of cells. A file that is not there says that its cells were not
//! prepared; then the device asks the map source itself.
use fm_domain::map::{is_name, CellId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many cells a side stand in one file: about 33 by 35 km, so that a Gebiet needs one or two of them.
const SIDE: i32 = 16;

/// The piece of one cell, and the day the map data is from (`2026-12-19`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prepared {
    pub name: String,
    pub stand: String,
}

/// The prepared cells of one square.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    cells: BTreeMap<String, Prepared>,
}

fn key(cell: CellId) -> String {
    format!("{}_{}", cell.x, cell.y)
}

impl Block {
    /// The path of the file `cell` stands in.
    pub fn path(cell: CellId) -> String {
        format!("b/{}_{}.json", cell.x.div_euclid(SIDE), cell.y.div_euclid(SIDE))
    }
    /// `None` when the bytes are not such a file.
    pub fn read(bytes: &[u8]) -> Option<Block> {
        serde_json::from_slice::<Block>(bytes).ok().filter(|b| b.cells.values().all(|p| is_name(&p.name)))
    }
    pub fn bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
    pub fn get(&self, cell: CellId) -> Option<&Prepared> {
        self.cells.get(&key(cell))
    }
    pub fn set(&mut self, cell: CellId, prepared: Prepared) {
        self.cells.insert(key(cell), prepared);
    }
    pub fn clear(&mut self, cell: CellId) {
        self.cells.remove(&key(cell));
    }
    pub fn all(&self) -> impl Iterator<Item = &Prepared> {
        self.cells.values()
    }
}

/// The path of a piece.
pub fn piece_path(name: &str) -> String {
    format!("s/{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_found_in_the_file_its_path_names_on_either_side_of_zero() {
        let at = |x, y| Block::path(CellId { x, y });
        assert_eq!(at(433, 2560), "b/27_160.json");
        assert_eq!((at(0, 15), at(-1, -16), at(-17, 16)), ("b/0_0.json".into(), "b/-1_-1.json".into(), "b/-2_1.json".into()));
        let mut block = Block::default();
        block.set(CellId { x: -1, y: 2 }, Prepared { name: "a1".repeat(32), stand: "2026-12-19".into() });
        let back = Block::read(&block.bytes()).unwrap();
        assert_eq!((back.get(CellId { x: -1, y: 2 }).unwrap().stand.as_str(), back.get(CellId { x: 1, y: 2 })), ("2026-12-19", None));
        assert_eq!(Block::read(br#"{"cells":{"1_2":{"name":"../x","stand":""}}}"#), None, "a name goes into an address");
        assert_eq!(Block::read(b"<html>"), None);
    }
}
