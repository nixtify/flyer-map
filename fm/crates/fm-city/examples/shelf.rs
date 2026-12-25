//! Prepared pieces of the made-up place, for the browser flows: `cargo run -p fm-city --example shelf -- <folder>`.
//! Prints the outline of a Gebiet that is prepared, one of its cells and the path of the list that cell is in; and the outline of one that
//! lies in several prepared cells.
use fm_city::Shelf;
use fm_domain::map::cells_of;
use fm_maps::{derive, made_up, prepared::Block};
use std::path::Path;

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let mut shelf = Shelf::open(Path::new(&folder)).expect("a folder for the pieces");
    let ring = made_up::blocks(60, 0, 2, 2, 2.0);
    let cells = cells_of(&ring).expect("a small outline");
    let wide = made_up::blocks(14, 0, 3, 2, 2.0);
    let several = cells_of(&wide).expect("a small outline");
    assert!(several.len() > 1, "it lies across a border");
    for cell in cells.iter().chain(&several) {
        shelf.put(*cell, &derive(&made_up::for_cell(*cell), *cell).expect("derives"), "2026-01-01").expect("written");
    }
    shelf.close().expect("written");
    println!("{}", serde_json::json!({ "ring": ring, "wide": wide, "list": Block::path(cells[0]), "cell": format!("{}_{}", cells[0].x, cells[0].y) }));
}
