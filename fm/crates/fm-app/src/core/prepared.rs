//! The piece of a cell somebody prepared (`fm-city`): asked for before the map source, since it comes at once and from our own server. Whatever
//! is wrong with it, the map source is asked as if there were none.
use super::net;
use fm_domain::map::CellId;
use fm_maps::prepared::{piece_path, Block, ROUTE};
use std::collections::HashMap;

/// The lists read so far; a Gebiet lies in one or two. `None`: there is no such list.
#[derive(Default)]
pub struct Lists(HashMap<String, Option<Block>>);

async fn file(path: &str) -> Option<Vec<u8>> {
    match net::call("GET", &format!("{ROUTE}{path}"), None, false).await {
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
        let whole = fm_maps::name_of(&bytes) == name;
        fm_diag::count(if whole { "map.prepared" } else { "map.prepared.broken" }, 1);
        whole.then_some((bytes, name))
    }
}
