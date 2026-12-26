//! A piece: the houses and street pieces one cell owns, as bytes that name themselves. A house belongs to the cell its centre lies in, a
//! street piece to the cell it starts in, so the pieces of neighbouring cells never hold the same thing twice.
use crate::{
    binary,
    derive::{MapError, ENGINE},
};
use fm_domain::{map::CellId, Key};
use fm_field::Address;
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// The version of the bytes this build writes.
pub const FORMAT: u8 = 2;
/// How the bytes of every piece of this format begin. The edge of the server checks only this much of what it is given (reading a dense
/// piece whole may cost more than the 10 ms of a free request); every device reads a piece whole when it loads it.
pub const HEAD: &[u8] = b"FMK\x02";
/// The mark in front of the version, for every format from 2 on.
const MARK: &[u8] = b"FMK";
/// How a piece of format 1 begins: the same content as JSON, with the names of the fields below. Written until December 2026; Gebiete have
/// such pieces pinned for good, so they are read for good.
const HEAD_1: &[u8] = b"{\"v\":1,";

/// Do the bytes begin as a piece does, of any format that is read? A device that has not taken its update yet still writes the old one.
pub fn looks_like_piece(bytes: &[u8]) -> bool {
    bytes.starts_with(HEAD) || bytes.starts_with(HEAD_1)
}

/// What the bytes are to a browser. The old format is text, which the network packs on its way; the new one is small as it is.
pub fn content_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(HEAD_1) {
        "application/json"
    } else {
        "application/octet-stream"
    }
}

#[derive(Clone, Debug, PartialEq, PartialOrd, Deserialize)]
pub struct PieceStreet {
    pub key: Key,
    pub name: String,
    pub line: Vec<[f64; 2]>,
    #[serde(default)]
    pub path: bool,
}

#[derive(Clone, Debug, PartialEq, PartialOrd, Deserialize)]
pub struct PieceHouse {
    pub key: Key,
    pub at: [f64; 2],
    pub ring: Vec<[f64; 2]>,
    /// Its courtyards.
    #[serde(default)]
    pub holes: Vec<Vec<[f64; 2]>>,
    /// The street piece it belongs to; it may lie in a neighbouring cell.
    #[serde(default)]
    pub street: Option<Key>,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub addr: Option<String>,
    /// Further addresses in the same building; one without a street stands on the street of the house.
    #[serde(default)]
    pub more: Vec<Address>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Piece {
    pub cell: CellId,
    /// Which derivation made it.
    pub engine: String,
    pub streets: Vec<PieceStreet>,
    pub houses: Vec<PieceHouse>,
}

/// The name of bytes: their SHA-256 in lower-case hex.
pub fn name_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

impl Piece {
    /// The piece of a cell with nothing in it.
    pub fn empty(cell: CellId) -> Piece {
        Piece { cell, engine: ENGINE.into(), streets: Vec::new(), houses: Vec::new() }
    }

    /// The bytes of the piece, the same for the same content whatever order it was made in and whatever the last digits of its coordinates.
    pub fn bytes(&self) -> Vec<u8> {
        binary::write(self)
    }

    /// The bytes and their name.
    pub fn seal(&self) -> (Vec<u8>, String) {
        let bytes = self.bytes();
        let name = name_of(&bytes);
        (bytes, name)
    }

    /// Read a piece that was loaded by its name: the bytes must be what the name says, and of a format this build knows.
    pub fn read(bytes: &[u8], name: &str) -> Result<Piece, MapError> {
        if name_of(bytes) != name {
            return Err(MapError::NotItsName);
        }
        if bytes.starts_with(HEAD_1) {
            return serde_json::from_slice(bytes).map_err(|_| MapError::Unreadable);
        }
        match bytes.strip_prefix(MARK).and_then(|rest| rest.first()) {
            Some(&FORMAT) => binary::read(bytes).ok_or(MapError::Unreadable),
            Some(&newer) => Err(MapError::Format(newer)),
            None => Err(MapError::Unreadable),
        }
    }
}
