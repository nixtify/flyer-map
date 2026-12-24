//! From the extract to the shelf, and what was found on the way.
use crate::{Area, Content, Extract, Failure, Shelf};
use fm_domain::map::CellId;
use fm_maps::{fetch_box, Piece};
use std::fmt;

/// What was prepared, in numbers: enough to see a gap in the data or in the reading of it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub cells: usize,
    /// Cells inside the area in which the extract has nothing at all. They are not prepared: it may just not reach there.
    pub blank: usize,
    /// Cells not prepared because a building in them or right beside them is there only in part.
    pub torn: usize,
    pub bytes: usize,
    pub largest: usize,
    pub streets: usize,
    pub houses: usize,
    pub without_number: usize,
    pub without_street: usize,
    pub further_addresses: usize,
    /// Elements that were of no use, by the reason.
    pub dropped: Vec<(&'static str, usize)>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} cells ({} kB, the largest {} kB)", self.cells, self.bytes / 1024, self.largest / 1024)?;
        writeln!(f, "not prepared: {} cells with nothing in the extract, {} with a building that is there only in part", self.blank, self.torn)?;
        writeln!(
            f,
            "{} houses: {} without a number, {} without a street near them; {} further addresses",
            self.houses, self.without_number, self.without_street, self.further_addresses
        )?;
        writeln!(f, "{} street pieces", self.streets)?;
        for (reason, count) in &self.dropped {
            writeln!(f, "of no use: {reason} {count}")?;
        }
        Ok(())
    }
}

impl Report {
    fn count(&mut self, piece: &Piece, bytes: usize) {
        self.cells += 1;
        self.bytes += bytes;
        self.largest = self.largest.max(bytes);
        self.streets += piece.streets.len();
        self.houses += piece.houses.len();
        self.without_number += piece.houses.iter().filter(|h| h.number.is_empty()).count();
        self.without_street += piece.houses.iter().filter(|h| h.street.is_none()).count();
        self.further_addresses += piece.houses.iter().map(|h| h.more.len()).sum::<usize>();
    }
}

/// The cells whose surroundings lie in the area as well: what a device would ask the source for (`fetch_box`) is all there.
fn whole_cells([west, south, east, north]: Area) -> impl Iterator<Item = CellId> {
    let (first, last) = (CellId::of([west, south]), CellId::of([east, north]));
    (first.x..=last.x).flat_map(move |x| (first.y..=last.y).map(move |y| CellId { x, y })).filter(move |cell| {
        let [s, w, n, e] = fetch_box(*cell);
        w >= west && s >= south && e <= east && n <= north
    })
}

fn touch([s, w, n, e]: [f64; 4], [west, south, east, north]: Area) -> bool {
    w <= east && west <= e && s <= north && south <= n
}

/// Prepare every whole cell of the extract, or of the part of it that `area` names.
pub fn prepare(extract: &Extract, area: Option<Area>, shelf: &mut Shelf) -> Result<Report, Failure> {
    let [west, south, east, north] = area.unwrap_or(extract.area);
    let [w, s, e, n] = extract.area;
    let area = [west.max(w), south.max(s), east.min(e), north.min(n)];
    let Content { raw, stats, torn } = extract.read()?;
    let mut pieces = fm_maps::pieces(&raw).map_err(Failure::Derive)?;
    drop(raw);
    let mut report = Report { dropped: stats.dropped, ..Report::default() };
    for cell in whole_cells(area) {
        match pieces.remove(&cell) {
            _ if torn.iter().any(|t| touch(fetch_box(cell), *t)) => {
                report.torn += 1;
                shelf.clear(cell);
            }
            Some(piece) => {
                let bytes = shelf.put(cell, &piece, &extract.stand)?;
                report.count(&piece, bytes);
            }
            None => {
                report.blank += 1;
                shelf.clear(cell);
            }
        }
    }
    Ok(report)
}
