//! The piece of a cell somebody prepared (`fm-city`): asked for before the map source, since it comes at once and from our own server. Whatever
//! is wrong with it, the map source is asked as if there were none.
use super::net;
use fm_domain::map::CellId;
use fm_maps::prepared::{piece_path, Block, ROUTE};
use std::collections::HashMap;

/// What was heard while the map of one Gebiet is made.
#[derive(Default)]
pub struct Lists {
    /// The lists read so far; a Gebiet lies in one or two. `None`: there is no such list.
    read: HashMap<String, Option<Block>>,
    /// Our server did not answer: it is not asked again for this Gebiet, or every cell would wait as long.
    silent: bool,
}

/// So long is waited for a file (ms); the largest piece of a city has 333 kB.
const WAIT_MS: u32 = 15_000;

/// Are these the bytes of that name, and of a format this app knows? Prepared pieces may one day be of a newer one than an app that has not
/// taken its update yet; such an app makes its own.
fn good(bytes: &[u8], name: &str) -> bool {
    fm_maps::looks_like_piece(bytes) && fm_maps::name_of(bytes) == name
}

impl Lists {
    async fn file(&mut self, path: &str) -> Option<Vec<u8>> {
        if self.silent {
            return None;
        }
        let answer = net::get_within(&format!("{ROUTE}{path}"), WAIT_MS).await;
        self.silent = answer.is_err();
        answer.ok().filter(|(status, _)| *status == 200).map(|(_, bytes)| bytes)
    }

    /// The bytes of the piece of `cell` and their name.
    pub async fn piece(&mut self, cell: CellId) -> Option<(Vec<u8>, String)> {
        let path = Block::path(cell);
        if !self.read.contains_key(&path) {
            let list = self.file(&path).await.and_then(|bytes| Block::read(&bytes));
            self.read.insert(path.clone(), list);
        }
        let name = self.read.get(&path)?.as_ref()?.get(cell)?.name.clone();
        let bytes = self.file(&piece_path(&name)).await?;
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
