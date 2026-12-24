//! The piece of a cell somebody prepared (`fm-city`): asked for before the map source, since it comes at once and from our own server. Whatever
//! is wrong with it, the map source is asked as if there were none.
use super::net;
use fm_domain::map::CellId;
use fm_maps::prepared::{piece_path, Block, ROUTE};
use std::collections::HashMap;

/// The lists read so far; a Gebiet lies in one or two. `None`: there is no such list.
#[derive(Default)]
pub struct Lists(HashMap<String, Option<Block>>);

/// So long is waited for a file (ms); the largest piece of a city has 333 kB.
const WAIT_MS: u32 = 15_000;

/// Are these the bytes of that name, and of a format this app knows? Prepared pieces may one day be of a newer one than an app that has not
/// taken its update yet; such an app makes its own.
fn good(bytes: &[u8], name: &str) -> bool {
    fm_maps::looks_like_piece(bytes) && fm_maps::name_of(bytes) == name
}

async fn file(path: &str) -> Option<Vec<u8>> {
    match net::get_within(&format!("{ROUTE}{path}"), WAIT_MS).await {
        Ok((200, bytes)) => Some(bytes),
        _ => None,
    }
}

impl Lists {
    /// The bytes of the piece of `cell` and their name.
    pub async fn piece(&mut self, cell: CellId) -> Option<(Vec<u8>, String)> {
        let path = Block::path(cell);
        if !self.0.contains_key(&path) {
            let list = file(&path).await.and_then(|bytes| Block::read(&bytes));
            self.0.insert(path.clone(), list);
        }
        let name = self.0.get(&path)?.as_ref()?.get(cell)?.name.clone();
        let bytes = file(&piece_path(&name)).await?;
        let good = good(&bytes, &name);
        fm_diag::count(if good { "map.prepared" } else { "map.prepared.unusable" }, 1);
        good.then_some((bytes, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_that_is_broken_or_of_a_format_to_come_is_as_good_as_none() {
        let (bytes, name) = fm_maps::Piece::empty(CellId { x: 1, y: 2 }).seal();
        assert!(good(&bytes, &name));
        assert!(!good(&bytes[1..], &name) && !good(&[&bytes[..], b" "].concat(), &name));
        let newer = [b"FMK\x03", &bytes[4..]].concat();
        assert!(!good(&newer, &fm_maps::name_of(&newer)));
    }
}
