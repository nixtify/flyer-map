//! The piece of a cell somebody prepared (`fm-city`): asked for before the map source, since it comes at once and from our own server. Whatever
//! is wrong with it, the map source is asked as if there were none.
use super::net;
use fm_domain::map::CellId;
use fm_maps::prepared::{piece_path, Block, ROUTE};
use futures_util::future::join_all;
use std::{
    cell::Cell,
    collections::{BTreeSet, HashMap},
};

/// What was heard while the map of one Gebiet is made.
#[derive(Default)]
pub struct Lists {
    /// The lists its cells stand in, by their path: a Gebiet lies in one or two.
    read: HashMap<String, Block>,
    /// Our server did not answer: it is not asked again for this Gebiet, or every cell would wait as long.
    silent: Cell<bool>,
}

/// So long is waited for a file (ms); the largest piece of a city has 333 kB.
const WAIT_MS: u32 = 15_000;

/// Are these the bytes of that name, and of a format this app knows? Prepared pieces may one day be of a newer one than an app that has not
/// taken its update yet; such an app makes its own.
fn good(bytes: &[u8], name: &str) -> bool {
    fm_maps::looks_like_piece(bytes) && fm_maps::name_of(bytes) == name
}

impl Lists {
    /// The lists for these cells, asked for at once.
    pub async fn of(cells: &[CellId]) -> Lists {
        let mut lists = Lists::default();
        let paths: BTreeSet<String> = cells.iter().map(|cell| Block::path(*cell)).collect();
        let heard = join_all(paths.iter().map(|path| lists.file(path))).await;
        // one list that stays away while the other comes does not make the server silent
        if heard.iter().any(Option::is_some) {
            lists.silent.set(false);
        }
        lists.read = paths.into_iter().zip(heard).filter_map(|(path, bytes)| Some((path, Block::read(&bytes?)?))).collect();
        lists
    }

    async fn file(&self, path: &str) -> Option<Vec<u8>> {
        if self.silent.get() {
            return None;
        }
        let answer = net::get_within(&format!("{ROUTE}{path}"), WAIT_MS).await;
        if answer.is_err() {
            self.silent.set(true);
        }
        answer.ok().filter(|(status, _)| *status == 200).map(|(_, bytes)| bytes)
    }

    /// The bytes of the piece of `cell` and their name.
    pub async fn piece(&self, cell: CellId) -> Option<(Vec<u8>, String)> {
        let name = self.read.get(&Block::path(cell))?.get(cell)?.name.clone();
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
