//! A large Aktion for measuring: a whole city of Gebiete, partly done, and nobody else at work, so that whatever the app does while nobody
//! touches it is its own doing. Put in through the server's front door, like the try-out Aktion.
use crate::{
    furnish::{put, stamp, store},
    Local,
};
use fm_domain::{Art, BlattId, Body, GebietId, GebietIn, GruppeId, GruppeIn, Join, LaufId, LaufIn, MarkIn, Status};
use fm_maps::{assemble, made_up, Piece};
use std::collections::BTreeMap;

/// Gebiete per side of the city, and the blocks of one (columns, rows): about 400 houses each, 40 000 in all.
const SIDE: i64 = 10;
const BLOCKS: (i64, i64) = (9, 6);
const HOUR: u64 = 60 * 60 * 1000;
const GRUPPEN: [&str; 5] = ["Nord", "Süd", "Ost", "West", "Mitte"];
/// How much is done, in percent of the houses: from nothing to all of it, 45 in the mean, spread over the city.
const DONE: [u64; 10] = [0, 100, 45, 20, 70, 10, 90, 30, 60, 25];

fn done(n: i64) -> u64 {
    DONE[((n * 7 + n / SIDE * 3) % 10) as usize]
}

pub(crate) fn build(local: &mut Local, now: u64) {
    for (n, name) in GRUPPEN.iter().enumerate() {
        let gruppe = GruppeIn { id: gruppe_id(n), name: (*name).into(), color: n as u8, size: None, schalter: None, base_rev: 0 };
        put(local, "p-kim", Body::Gruppe { gruppe }, now);
    }
    let mut pieces: BTreeMap<String, Piece> = BTreeMap::new();
    for n in 0..SIDE * SIDE {
        gebiet(local, n, &mut pieces, now);
    }
    store(local);
}

fn gruppe_id(n: usize) -> GruppeId {
    GruppeId::new(format!("g{n}"))
}

fn gebiet(local: &mut Local, n: i64, pieces: &mut BTreeMap<String, Piece>, now: u64) {
    let (w, h) = BLOCKS;
    let ring = made_up::blocks((n % SIDE) * w, (n / SIDE) * h, w, h, 2.0);
    let id = GebietId::new(format!("stadt-{n}"));
    let gebiet = GebietIn {
        id: id.clone(),
        art: Art::Austeilen,
        gruppe: Some(gruppe_id(n as usize % GRUPPEN.len())),
        einsammeln: None,
        parent: None,
        name: format!("Stadt {}", n + 1),
        ring: ring.clone(),
        base_rev: 0,
    };
    put(local, "p-kim", Body::Gebiet { gebiet }, now);
    let cells = fm_domain::map::cells_of(&ring).unwrap_or_default();
    for cell in &cells {
        if pieces.values().any(|p| p.cell == *cell) {
            continue;
        }
        let Ok(piece) = fm_maps::derive(&local.source(*cell), *cell) else { continue };
        if let Ok(name) = local.upload(piece.bytes()) {
            pieces.insert(name, piece);
        }
    }
    let named: Vec<(String, Piece)> = pieces.iter().filter(|(_, p)| cells.contains(&p.cell)).map(|(n, p)| (n.clone(), p.clone())).collect();
    if let Some(map) = fm_maps::pins(&ring, &named) {
        put(local, "p-kim", Body::MapPin { gebiet: id.clone(), base_rev: 1, map }, now);
    }
    let field = assemble(&named.into_iter().map(|(_, p)| p).collect::<Vec<_>>(), &ring);
    // done in a Lauf that has ended: nobody is out there any more
    let (lauf, began) = (LaufId::new(format!("lauf-{n}")), now - 2 * HOUR);
    let marks: Vec<MarkIn> = (0u64..)
        .zip(&field.houses)
        .filter(|_| local.roll(100) < done(n))
        .map(|(i, house)| MarkIn {
            key: house.key.clone(),
            status: Status::Completed,
            op: stamp("p-kim", began + 1 + i, 0),
            lauf: Some(lauf.clone()),
            nachtrag: false,
        })
        .collect();
    if marks.is_empty() {
        return;
    }
    let run = LaufIn { id: lauf.clone(), blatt: BlattId::own(&id), persons: 1, join: Join::Team, sonder: false, at: None };
    put(local, "p-kim", Body::RunStart { run }, began);
    for chunk in marks.chunks(fm_domain::limits::MAX_MARKS) {
        put(local, "p-kim", Body::Marks { blatt: BlattId::own(&id), marks: chunk.to_vec() }, now - HOUR);
    }
    put(local, "p-kim", Body::RunEnd { id: lauf, at: None }, now - HOUR);
}
