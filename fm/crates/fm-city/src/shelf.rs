//! The folder the prepared pieces lie in, as it is served. Preparing another city adds to it; preparing the same one again takes the place of
//! the old pieces.
use crate::Failure;
use fm_domain::map::{is_name, CellId};
use fm_maps::{
    prepared::{piece_path, Block, Prepared},
    Piece,
};
use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

pub struct Shelf {
    root: PathBuf,
    /// Every list, by its path.
    blocks: BTreeMap<PathBuf, Block>,
}

/// The files of a folder; none when it is not there yet.
fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read_dir(folder) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        entries => entries?.map(|e| e.map(|e| e.path())).collect(),
    }
}

/// Whole or not at all: a run that is broken off leaves no half file behind under its name.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, bytes)?;
    fs::rename(&new, path)
}

impl Shelf {
    pub fn open(root: &Path) -> Result<Shelf, Failure> {
        let mut blocks = BTreeMap::new();
        for path in files(&root.join("b"))?.into_iter().filter(|p| p.extension().is_some_and(|e| e == "json")) {
            let block = Block::read(&fs::read(&path)?).ok_or_else(|| Failure::Shelf(path.clone()))?;
            blocks.insert(path, block);
        }
        fs::create_dir_all(root.join("b"))?;
        fs::create_dir_all(root.join("s"))?;
        Ok(Shelf { root: root.to_path_buf(), blocks })
    }

    /// Put the piece of a cell there; how many bytes it has.
    pub fn put(&mut self, cell: CellId, piece: &Piece, stand: &str) -> Result<usize, Failure> {
        let (bytes, name) = piece.seal();
        write(&self.root.join(piece_path(&name)), &bytes)?;
        self.blocks.entry(self.root.join(Block::path(cell))).or_default().set(cell, Prepared { name, stand: stand.into() });
        Ok(bytes.len())
    }

    /// The cell is not prepared any more: devices ask the map source for it again.
    pub fn clear(&mut self, cell: CellId) {
        if let Some(block) = self.blocks.get_mut(&self.root.join(Block::path(cell))) {
            block.clear(cell);
        }
    }

    /// Write the lists, and take away the pieces no list names any more. A Gebiet that has one of those pinned has its own copy.
    pub fn close(self) -> Result<(), Failure> {
        for (path, block) in &self.blocks {
            write(path, &block.bytes())?;
        }
        let named: HashSet<&str> = self.blocks.values().flat_map(Block::all).map(|p| p.name.as_str()).collect();
        for path in files(&self.root.join("s"))? {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            // also what a run that was broken off had begun to write
            let begun = name.strip_suffix(".new").is_some_and(is_name);
            if begun || is_name(name) && !named.contains(name) {
                fs::remove_file(&path)?;
            }
        }
        Ok(())
    }
}
