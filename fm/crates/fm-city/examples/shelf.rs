//! Prepared pieces of the made-up place, for the browser flows: `cargo run -p fm-city --example shelf -- <folder>`.
//! Prints the outline of a Gebiet that is prepared, one of its cells and the path of the list that cell is in; and the outlines of two, side by
//! side, that each lie in two prepared cells, with the first cell of the second.
use fm_city::Shelf;
use fm_domain::map::cells_of;
use fm_maps::{derive, made_up, prepared::Block};
use std::path::Path;

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let mut shelf = Shelf::open(Path::new(&folder)).expect("a folder for the pieces");
    let ring = made_up::blocks(60, 0, 2, 2, 2.0);
    let cells = cells_of(&ring).expect("a small outline");
    let wide = [0, 2].map(|j| made_up::blocks(14, j, 3, 2, 2.0));
    let across = wide.each_ref().map(|ring| cells_of(ring).expect("a small outline"));
    assert!(across.iter().all(|cells| cells.len() == 2), "they lie across a border");
    for cell in cells.iter().chain(across.iter().flatten()) {
        shelf.put(*cell, &derive(&made_up::for_cell(*cell), *cell).expect("derives"), "2026-01-01").expect("written");
    }
    shelf.close().expect("written");
    let key = |cell: fm_domain::map::CellId| format!("{}_{}", cell.x, cell.y);
    println!("{}", serde_json::json!({ "ring": ring, "wide": wide, "first": key(across[1][0]), "list": Block::path(cells[0]), "cell": key(cells[0]) }));
}
