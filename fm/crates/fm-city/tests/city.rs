//! A small town through the whole tool: an extract in, a folder as it is served out.
mod support;

use fm_city::{prepare, Extract, Failure, Report, Shelf};
use fm_domain::map::CellId;
use fm_maps::{prepared::*, Piece};
use std::{
    fs,
    path::{Path, PathBuf},
};
use support::{Tags, Town};

/// Cells (433, 2560) and (434, 2560) with their surroundings; the edge between them is at 13.02.
const AREA: [f64; 4] = [12.985, 51.195, 13.055, 51.225];
const WEST: CellId = CellId { x: 433, y: 2560 };
const EAST: CellId = CellId { x: 434, y: 2560 };
/// 19 December 2026
const DAY: i64 = 1_797_638_400;

const ROAD: Tags = &[("highway", "residential"), ("name", "Marktstraße")];
const HOUSE: Tags = &[("building", "house"), ("addr:street", "Marktstraße"), ("addr:housenumber", "1")];

/// A folder of the test, empty at first.
fn folder(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// One step is about 7 m by 11 m.
fn at(x: f64, y: f64) -> [f64; 2] {
    [13.018 + x * 0.0001, 51.205 + y * 0.0001]
}

impl Town {
    fn line(&mut self, id: i64, points: &[(f64, f64)], tags: Tags) {
        let first = id * 100;
        self.nodes.extend(points.iter().enumerate().map(|(i, p)| (first + i as i64, at(p.0, p.1), &[][..])));
        self.ways.push((id, (first..first + points.len() as i64).collect(), tags));
    }
    fn block(&mut self, id: i64, x: f64, y: f64, side: f64, tags: Tags) {
        self.line(id, &[(x, y), (x + side, y), (x + side, y + side), (x, y + side)], tags);
        let ring = &mut self.ways.last_mut().unwrap().1;
        ring.push(ring[0]);
    }
}

/// A street over the edge of the two cells, a house on either side, a block with a courtyard and an entrance.
fn town() -> Town {
    let mut town = Town::default();
    town.line(1, &[(0.0, 0.0), (40.0, 0.0)], ROAD);
    town.block(2, 5.0, 1.0, 2.0, HOUSE);
    town.block(3, 30.0, 1.0, 2.0, HOUSE);
    town.block(4, 10.0, 1.0, 6.0, &[]);
    town.block(5, 12.0, 3.0, 2.0, &[]);
    town.relations.push((9, vec![(4, "outer"), (5, "inner")], &[("type", "multipolygon"), ("building", "apartments")]));
    // the same building as a set of its parts, as 3D maps draw it: not a house of its own
    town.relations.push((11, vec![(4, "outline")], &[("type", "building"), ("building", "apartments"), ("addr:housenumber", "7")]));
    town.nodes.push((7, at(11.0, 1.5), &[("addr:housenumber", "7"), ("addr:street", "Marktstraße")]));
    town
}

fn run(town: &Town, name: &str, shelf: &Path) -> Result<Report, Failure> {
    let path = folder(name).join("town.osm.pbf");
    town.write(&path, Some(AREA), Some(DAY));
    let mut shelf = Shelf::open(shelf)?;
    let report = prepare(&Extract::open(&path)?, None, &mut shelf)?;
    shelf.close()?;
    Ok(report)
}

/// The piece of a cell as a device would fetch it.
fn fetch(shelf: &Path, cell: CellId) -> Option<(Prepared, Piece)> {
    let block = Block::read(&fs::read(shelf.join(Block::path(cell))).ok()?)?;
    let prepared = block.get(cell)?.clone();
    let piece = Piece::read(&fs::read(shelf.join(piece_path(&prepared.name))).unwrap(), &prepared.name).unwrap();
    Some((prepared, piece))
}
fn houses(piece: &Piece) -> Vec<(&str, &str, usize)> {
    piece.houses.iter().map(|h| (h.key.as_str(), h.number.as_str(), h.holes.len())).collect()
}

#[test]
fn a_town_is_laid_out_as_devices_fetch_it() {
    let shelf = folder("laid-out");
    let report = run(&town(), "laid-out-extract", &shelf).unwrap();
    assert_eq!((report.cells, report.blank, report.houses, report.without_number, report.without_street), (2, 0, 3, 0, 0));
    assert_eq!(report.dropped, vec![]);
    let (west, piece) = fetch(&shelf, WEST).unwrap();
    assert_eq!(west.stand, "2026-12-19");
    assert_eq!((piece.cell, houses(&piece)), (WEST, vec![("h:h2", "1", 0), ("h:r9", "7", 1)]));
    let (_, piece) = fetch(&shelf, EAST).unwrap();
    assert_eq!((piece.cell, houses(&piece)), (EAST, vec![("h:h3", "1", 0)]));
    assert_eq!(fetch(&shelf, CellId { x: 435, y: 2560 }), None, "only a part of it is in the extract");
}

#[test]
fn a_part_of_an_extract_can_be_prepared_alone_and_what_is_blank_is_left_out() {
    let path = folder("part-extract").join("town.osm.pbf");
    let wide = [AREA[0], AREA[1], AREA[2] + 0.03, AREA[3]];
    town().write(&path, Some(wide), Some(DAY));
    let extract = Extract::open(&path).unwrap();
    let mut shelf = Shelf::open(&folder("part-a")).unwrap();
    let all = prepare(&extract, None, &mut shelf).unwrap();
    assert_eq!((all.cells, all.blank), (2, 1), "the extract may just not reach the third cell");
    let mut shelf = Shelf::open(&folder("part-b")).unwrap();
    let west = prepare(&extract, Some([0.0, 0.0, 13.025, 90.0]), &mut shelf).unwrap();
    assert_eq!((west.cells, west.houses), (1, 2));
}

#[test]
fn preparing_again_replaces_the_old_and_keeps_the_neighbours() {
    let shelf = folder("again");
    run(&town(), "again-first", &shelf).unwrap();
    let (east, _) = fetch(&shelf, EAST).unwrap();
    let (old, _) = fetch(&shelf, WEST).unwrap();
    // another city far away, and something that is not ours
    let far = CellId { x: -5, y: 7 };
    let mut other = Shelf::open(&shelf).unwrap();
    other.put(far, &Piece::empty(far), "2025-01-01").unwrap();
    other.close().unwrap();
    fs::write(shelf.join("s/readme.txt"), "").unwrap();
    // a run that was broken off while it wrote a piece
    fs::write(shelf.join("s").join(format!("{}.new", old.name)), "half").unwrap();
    let mut changed = town();
    changed.block(6, 18.0, 1.0, 1.0, HOUSE);
    run(&changed, "again-second", &shelf).unwrap();
    let (new, piece) = fetch(&shelf, WEST).unwrap();
    assert_eq!((piece.houses.len(), new.name == old.name), (3, false));
    assert_eq!(fetch(&shelf, EAST).unwrap().0.name, east.name, "the same content, the same name");
    assert!(fetch(&shelf, far).is_some());
    let mut left: Vec<String> = fs::read_dir(shelf.join("s")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    assert_eq!((left.len(), left.contains(&old.name), left.contains(&"readme.txt".into())), (4, false, true));
}

#[test]
fn an_extract_cut_through_its_ways_is_refused() {
    let mut town = town();
    town.nodes.retain(|n| n.0 != 101);
    assert!(matches!(run(&town, "cut-extract", &folder("cut")), Err(Failure::Torn(1))), "the road runs on, nobody knows where");
}

#[test]
fn a_cell_with_only_a_part_of_a_building_is_not_prepared_any_more() {
    let shelf = folder("torn");
    run(&town(), "torn-first", &shelf).unwrap();
    assert!(fetch(&shelf, WEST).is_some());
    let mut town = town();
    town.block(8, -40.0, 1.0, 2.0, &[]);
    town.relations.push((10, vec![(8, "outer"), (77, "outer")], &[("type", "multipolygon"), ("building", "yes")]));
    let report = run(&town, "torn-second", &shelf).unwrap();
    assert_eq!((report.cells, report.torn, report.dropped), (1, 1, vec![("relation_leaves_the_extract", 1)]));
    assert_eq!((fetch(&shelf, WEST), fetch(&shelf, EAST).is_some()), (None, true));
    // nor one that has become blank
    run(&Town::default(), "torn-third", &shelf).unwrap();
    assert_eq!(fetch(&shelf, EAST), None);
}

#[test]
fn a_file_that_does_not_say_what_it_covers_is_refused() {
    let path = folder("refused").join("town.osm.pbf");
    town().write(&path, None, Some(DAY));
    assert!(matches!(Extract::open(&path), Err(Failure::Missing(_))));
    town().write(&path, Some(AREA), None);
    assert!(matches!(Extract::open(&path), Err(Failure::Missing(_))));
    fs::write(&path, "<html>").unwrap();
    assert!(Extract::open(&path).is_err());
    let shelf = folder("refused-shelf");
    fs::create_dir_all(shelf.join("b")).unwrap();
    fs::write(shelf.join("b/1_1.json"), "{").unwrap();
    assert!(matches!(Shelf::open(&shelf), Err(Failure::Shelf(_))), "nothing is written over what is not understood");
}
