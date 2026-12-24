//! Prepared pieces of the made-up place, for the browser flows: `cargo run -p fm-city --example shelf -- <folder>`. Prints the outline of a
//! Gebiet that is prepared, one of its cells and the path of the list that cell is in. The cell the place begins in has a piece that is not what its name says, as a file
//! broken on its way would be.
use fm_city::Shelf;
use fm_domain::map::{cells_of, CellId};
use fm_maps::{
    derive, made_up,
    prepared::{piece_path, Block},
};
use std::{fs, path::Path};

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let folder = Path::new(&folder);
    let mut shelf = Shelf::open(folder).expect("a folder for the pieces");
    let ring = made_up::blocks(60, 0, 2, 2, 2.0);
    let first = CellId::of(made_up::blocks(3, 0, 2, 2, 2.0)[0]);
    let cells = cells_of(&ring).expect("a small outline");
    assert!(!cells.contains(&first), "the broken piece must not be in the way");
    for cell in cells.iter().chain([&first]) {
        shelf.put(*cell, &derive(&made_up::for_cell(*cell), *cell).expect("derives"), "2026-01-01").expect("written");
    }
    shelf.close().expect("written");
    let list = Block::read(&fs::read(folder.join(Block::path(first))).expect("its list")).expect("a list");
    fs::write(folder.join(piece_path(&list.get(first).expect("prepared").name)), "broken").expect("written");
    println!("{}", serde_json::json!({ "ring": ring, "list": Block::path(cells[0]), "cell": format!("{}_{}", cells[0].x, cells[0].y) }));
}
