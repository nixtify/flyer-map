//! A sheet as stored and as sent: cut into parts by the key, so that a change rewrites a small block and not the whole Gebiet, and a device can
//! fetch a big Gebiet piece by piece. The same bytes lie in the server's storage and travel to the device; nobody recodes them on the way.
//!
//! A part is compact JSON: the people are listed once, each mark is an array `[key, status, stamp, person, removed]`.
use crate::{
    clock::OpId,
    ids::{LaufId, NoteId},
    key::Key,
    model::Notiz,
    schicht::{Geltungen, Schicht},
    sheet::{Mark, Sheet},
    status::Status,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: u8 = 1;

/// One part of a sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub v: u8,
    /// The people named in this part; marks point into this list.
    pub by: Vec<String>,
    /// `(key, status, stamp, person, removed)`
    pub m: Vec<(Key, u8, OpId, u32, u8)>,
    pub n: Vec<Notiz>,
    /// The marks made in a Lauf, by their position in `m`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub l: BTreeMap<LaufId, Vec<u32>>,
    /// What lies beneath the marks: `(the position in m, status, stamp, person, removed, the position of its Lauf in r)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub d: Vec<(u32, u8, OpId, u32, u8, Option<u32>)>,
    /// The Läufe named in `d`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub r: Vec<LaufId>,
    /// What was said about Läufe of the sheet; all of it is in part 0.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub g: Geltungen,
}

/// FNV-1a, 64 bit: the same on every machine, which a part number must be.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// The part a mark lives in, of `parts` parts.
pub fn part_of_key(key: &Key, parts: u32) -> u32 {
    (fnv(key.as_str()) % u64::from(parts.max(1))) as u32
}

/// The part a note lives in.
pub fn part_of_note(id: &NoteId, parts: u32) -> u32 {
    (fnv(id.as_str()) % u64::from(parts.max(1))) as u32
}

/// The names of a part, each listed once and then spoken of by its position.
#[derive(Default)]
struct Named(BTreeMap<String, u32>);

impl Named {
    fn place<T: Clone + std::fmt::Display>(&mut self, name: &T, list: &mut Vec<T>) -> u32 {
        let next = list.len() as u32;
        let at = *self.0.entry(name.to_string()).or_insert(next);
        if at == next {
            list.push(name.clone());
        }
        at
    }
}

/// The parts `wanted` of a sheet cut into `parts` parts.
pub fn cut(sheet: &Sheet, parts: u32, wanted: impl Fn(u32) -> bool) -> BTreeMap<u32, Part> {
    let mut out: BTreeMap<u32, Part> = (0..parts.max(1)).filter(|p| wanted(*p)).map(|p| (p, Part { v: VERSION, ..Part::default() })).collect();
    let mut named: BTreeMap<u32, (Named, Named)> = BTreeMap::new();
    for (key, mark) in &sheet.marks {
        let number = part_of_key(key, parts);
        let Some(part) = out.get_mut(&number) else { continue };
        let (people, laeufe) = named.entry(number).or_default();
        let (at, by) = (part.m.len() as u32, people.place(&mark.by, &mut part.by));
        for s in &mark.darunter {
            let by = people.place(&s.by, &mut part.by);
            let lauf = s.lauf.as_ref().map(|lauf| laeufe.place(lauf, &mut part.r));
            part.d.push((at, s.status.index() as u8, s.op.clone(), by, u8::from(s.removed), lauf));
        }
        if let Some(lauf) = &mark.lauf {
            part.l.entry(lauf.clone()).or_default().push(at);
        }
        part.m.push((key.clone(), mark.status.index() as u8, mark.op.clone(), by, u8::from(mark.removed)));
    }
    if let Some(first) = out.get_mut(&0) {
        first.g.clone_from(&sheet.geltung);
    }
    for note in sheet.notes.values() {
        if let Some(part) = out.get_mut(&part_of_note(&note.id, parts)) {
            part.n.push(note.clone());
        }
    }
    out
}

impl Part {
    /// Lay this part over a sheet. `false`: the part is not one of ours (another version, a status, a person or a Lauf that does not exist).
    pub fn lay_over(self, sheet: &mut Sheet) -> bool {
        if self.v != VERSION {
            return false;
        }
        let mut laeufe: BTreeMap<u32, LaufId> = self.l.into_iter().flat_map(|(lauf, at)| at.into_iter().map(move |i| (i, lauf.clone()))).collect();
        let layer = |status: u8, op, person: u32, removed: u8, lauf| {
            let (status, by) = (*Status::ALL.get(usize::from(status))?, self.by.get(person as usize)?.clone());
            Some(Schicht { status, op, by, lauf, removed: removed != 0 })
        };
        let mut beneath: BTreeMap<u32, Vec<Schicht>> = BTreeMap::new();
        for (at, status, op, person, removed, lauf) in self.d {
            let lauf = match lauf.map(|at| self.r.get(at as usize)) {
                Some(None) => return false,
                known => known.flatten().cloned(),
            };
            let Some(layer) = layer(status, op, person, removed, lauf) else { return false };
            beneath.entry(at).or_default().push(layer);
        }
        for (lauf, word) in self.g {
            sheet.hear(&lauf, word);
        }
        for (i, (key, status, op, person, removed)) in (0..).zip(self.m) {
            let Some(top) = layer(status, op, person, removed, laeufe.remove(&i)) else { return false };
            sheet.put_mark(&key, Mark { darunter: beneath.remove(&i).unwrap_or_default(), ..Mark::of(top) });
        }
        for note in self.n {
            sheet.put_note(note);
        }
        true
    }
}
