//! From bytes to the piece. Anybody who may draw can have uploaded them: nothing is reserved because a number says so, whatever does not add
//! up is no piece, and neither is what would take more memory than any cell of the earth needs (a name is written once and used by many: a
//! few bytes can ask for a lot).
use super::{
    house,
    key::{house_text, Stem},
    square, street, Point, EAST_MOST, MAX_TEXT, NORTH_MOST, SCALE,
};
use crate::piece::{Piece, PieceHouse, PieceStreet, HEAD};
use fm_domain::{map::CellId, Key};
use fm_field::Address;

fn degrees(p: Point) -> [f64; 2] {
    p.map(|x| x as f64 / SCALE)
}

/// What a piece may take in memory, in bytes. The densest cell of Bremen takes 4 MB.
const MOST: usize = 64 * 1024 * 1024;

struct In<'a> {
    bytes: &'a [u8],
    at: Point,
    /// What is left of [`MOST`].
    left: usize,
}

impl In<'_> {
    fn number(&mut self) -> Option<u64> {
        let mut n = 0;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.bytes.split_first()?;
            self.bytes = rest;
            n |= u64::from(byte & 127) << shift;
            if byte < 128 {
                return Some(n);
            }
        }
        None
    }
    fn signed(&mut self) -> Option<i64> {
        self.number().map(|n| (n >> 1) as i64 ^ -((n & 1) as i64))
    }
    fn text(&mut self) -> Option<&str> {
        let n = usize::try_from(self.number()?).ok().filter(|n| *n <= MAX_TEXT)?;
        let (text, rest) = self.bytes.split_at_checked(n)?;
        self.bytes = rest;
        std::str::from_utf8(text).ok()
    }
    /// Take the memory for one `T` and the text it brings.
    fn take<T>(&mut self, text: usize) -> Option<()> {
        self.left = self.left.checked_sub(size_of::<T>() + text)?;
        Some(())
    }
    /// A place on the earth.
    fn point(&mut self) -> Option<Point> {
        self.take::<[f64; 2]>(0)?;
        let next = [self.at[0].checked_add(self.signed()?)?, self.at[1].checked_add(self.signed()?)?];
        self.at = Some(next).filter(|p| (-EAST_MOST..=EAST_MOST).contains(&p[0]) && (-NORTH_MOST..=NORTH_MOST).contains(&p[1]))?;
        Some(self.at)
    }
    fn ring(&mut self) -> Option<Vec<[f64; 2]>> {
        self.take::<Vec<[f64; 2]>>(0)?;
        let n = self.number()?;
        if n == 1 {
            self.take::<[[f64; 2]; 5]>(0)?;
            return Some(square(self.at).map(degrees).to_vec());
        }
        let mut ring = Vec::new();
        for _ in 0..n / 2 {
            ring.push(degrees(self.point()?));
        }
        if n % 2 == 1 {
            ring.push(ring[0]);
        }
        Some(ring)
    }

    /// A copy of the name the next number stands for; `from` is the number of the first.
    fn name(&mut self, names: &[String], from: u64) -> Option<String> {
        let name = names.get(usize::try_from(self.number()?.checked_sub(from)?).ok()?)?;
        self.take::<String>(name.len())?;
        Some(name.clone())
    }

    fn streets(&mut self, names: &[String]) -> Option<Vec<PieceStreet>> {
        let mut streets = Vec::new();
        let (mut way, mut node) = (0i64, 0i64);
        for _ in 0..self.number()? {
            let has = self.number()?;
            let stem = if has & street::TEXT != 0 {
                self.text()?.to_string()
            } else {
                way = way.wrapping_add(self.signed()?);
                node = node.wrapping_add(self.signed()?);
                Stem { way, node, again: if has & street::AGAIN != 0 { self.number()? } else { 0 } }.text()
            };
            let name = self.name(names, 0)?;
            let (mut part, mut end) = (0u64, None);
            for _ in 0..self.number()? {
                let key = if has & street::PARTS != 0 {
                    part = part.checked_add(self.number()?)?;
                    Key::segment(&format!("{stem}~{part}"))
                } else {
                    Key::segment(&stem)
                };
                self.take::<PieceStreet>(key.as_str().len() + name.len())?;
                let n = self.number()?;
                let mut line = Vec::new();
                if n % 2 == 1 {
                    line.push(end?);
                }
                for _ in 0..n / 2 {
                    line.push(degrees(self.point()?));
                }
                end = line.last().copied();
                streets.push(PieceStreet { key, name: name.clone(), line, path: has & street::PATH != 0 });
            }
        }
        Some(streets)
    }

    fn house(&mut self, names: &[String], streets: &[PieceStreet], last: &mut (i64, i64)) -> Option<PieceHouse> {
        // its texts are in the bytes themselves, but for the names
        self.take::<PieceHouse>(0)?;
        let has = self.number()?;
        let key = match has & house::TEXT {
            house::TEXT => Key::house(self.text()?),
            kind => {
                last.0 = last.0.wrapping_add(self.signed()?);
                Key::house(&house_text(kind, last.0)?)
            }
        };
        let street = match has & house::STREET {
            house::NO_STREET => None,
            house::STREET_HERE => {
                last.1 = last.1.wrapping_add(self.signed()?);
                let key = &streets.get(usize::try_from(last.1).ok()?)?.key;
                self.take::<Key>(key.as_str().len())?;
                Some(key.clone())
            }
            house::STREET_ELSEWHERE => Some(Key::segment(self.text()?)),
            _ => return None,
        };
        let number = self.text()?.to_string();
        let addr = if has & house::ADDR != 0 { Some(self.name(names, 0)?) } else { None };
        let mut more = Vec::new();
        if has & house::MORE != 0 {
            for _ in 0..self.number()? {
                self.take::<Address>(0)?;
                let street = if self.bytes.first()? == &0 { self.number().and(None) } else { Some(self.name(names, 1)?) };
                more.push(Address { street, number: self.text()?.to_string() });
            }
        }
        let at = self.point()?;
        let ring = self.ring()?;
        let mut holes = Vec::new();
        if has & house::HOLES != 0 {
            for _ in 0..self.number()? {
                holes.push(self.ring()?);
            }
        }
        self.at = at;
        Some(PieceHouse { key, at: degrees(at), ring, holes, street, number, addr, more })
    }
}

/// `None` when the bytes are not a whole piece of this format, and nothing but one.
pub fn read(bytes: &[u8]) -> Option<Piece> {
    let mut from = In { bytes: bytes.strip_prefix(HEAD)?, at: [0, 0], left: MOST };
    let engine = from.text()?.to_string();
    let cell = CellId { x: from.signed()?.try_into().ok()?, y: from.signed()?.try_into().ok()? };
    let [west, south, ..] = cell.bounds();
    from.at = [west, south].map(|x| (x * SCALE).round() as i64);
    let mut names = Vec::new();
    for _ in 0..from.number()? {
        from.take::<String>(0)?;
        names.push(from.text()?.to_string());
    }
    let streets = from.streets(&names)?;
    let mut last = (0, 0);
    let mut houses = Vec::new();
    for _ in 0..from.number()? {
        houses.push(from.house(&names, &streets, &mut last)?);
    }
    from.bytes.is_empty().then_some(Piece { cell, engine, streets, houses })
}
