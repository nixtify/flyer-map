//! From a piece to its bytes.
use super::{
    house,
    key::{house_of, part_of, Stem},
    square, street, Point, SCALE,
};
use crate::piece::{Piece, PieceHouse, PieceStreet, HEAD};
use fm_domain::Key;
use std::{cmp::Ordering, collections::HashMap};

fn step(p: [f64; 2]) -> Point {
    p.map(|x| (x * SCALE).round() as i64)
}

#[derive(Default)]
struct Out<'a> {
    bytes: Vec<u8>,
    /// The names in the order they are first used.
    names: Vec<&'a str>,
    places: HashMap<&'a str, u64>,
    /// The last point written.
    at: Point,
}

impl<'a> Out<'a> {
    fn number(&mut self, mut n: u64) {
        while n >= 128 {
            self.bytes.push(n as u8 | 128);
            n >>= 7;
        }
        self.bytes.push(n as u8);
    }
    /// Small numbers of either sign stay short.
    fn signed(&mut self, n: i64) {
        self.number(((n << 1) ^ (n >> 63)) as u64);
    }
    fn text(&mut self, text: &str) {
        self.number(text.len() as u64);
        self.bytes.extend_from_slice(text.as_bytes());
    }
    fn name(&mut self, name: &'a str) -> u64 {
        *self.places.entry(name).or_insert_with(|| {
            self.names.push(name);
            self.names.len() as u64 - 1
        })
    }
    fn point(&mut self, p: Point) {
        self.signed(p[0].wrapping_sub(self.at[0]));
        self.signed(p[1].wrapping_sub(self.at[1]));
        self.at = p;
    }

    /// An outline around a house that stands at the last point. Twice the number of its points, and one more when it is closed; the point
    /// that closes it is not written. Closed with no points: the small square.
    fn ring(&mut self, ring: &[[f64; 2]]) {
        let points: Vec<Point> = ring.iter().map(|p| step(*p)).collect();
        if points == square(self.at) {
            return self.number(1);
        }
        let closed = points.len() > 1 && points.first() == points.last();
        let open = &points[..points.len() - usize::from(closed)];
        self.number(open.len() as u64 * 2 + u64::from(closed));
        open.iter().for_each(|p| self.point(*p));
    }

    fn house(&mut self, h: &'a PieceHouse, streets: &HashMap<&Key, u64>, last: &mut (i64, i64)) {
        let key = house_of(h.key.id());
        let here = h.street.as_ref().map(|s| streets.get(s));
        let has = |yes: bool, bit: u64| if yes { bit } else { 0 };
        let street = match here {
            None => house::NO_STREET,
            Some(Some(_)) => house::STREET_HERE,
            Some(None) => house::STREET_ELSEWHERE,
        };
        self.number(
            key.map_or(house::TEXT, |(kind, _)| kind)
                | street
                | has(h.addr.is_some(), house::ADDR)
                | has(!h.more.is_empty(), house::MORE)
                | has(!h.holes.is_empty(), house::HOLES),
        );
        match key {
            Some((_, number)) => {
                self.signed(number.wrapping_sub(last.0));
                last.0 = number;
            }
            None => self.text(h.key.id()),
        }
        match (here, &h.street) {
            (Some(Some(&place)), _) => {
                self.signed(place as i64 - last.1);
                last.1 = place as i64;
            }
            (_, Some(elsewhere)) => self.text(elsewhere.id()),
            (_, None) => {}
        }
        self.text(&h.number);
        if let Some(addr) = &h.addr {
            let name = self.name(addr);
            self.number(name);
        }
        if !h.more.is_empty() {
            self.number(h.more.len() as u64);
            for a in &h.more {
                let name = a.street.as_deref().map_or(0, |s| self.name(s) + 1);
                self.number(name);
                self.text(&a.number);
            }
        }
        let at = step(h.at);
        self.point(at);
        self.ring(&h.ring);
        if !h.holes.is_empty() {
            self.number(h.holes.len() as u64);
            h.holes.iter().for_each(|hole| self.ring(hole));
        }
        self.at = at;
    }
}

/// Street pieces that differ only in their part, in the order of the bytes: those with numbers first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Group<'a> {
    text: bool,
    stem: Option<Stem>,
    id: &'a str,
    name: &'a str,
    path: bool,
    parts: bool,
}

/// Each key once, whatever the order was.
fn unique<T: PartialOrd>(all: &[T], key: impl Fn(&T) -> &Key) -> Vec<&T> {
    let mut all: Vec<&T> = all.iter().collect();
    all.sort_by(|a, b| key(a).cmp(key(b)).then_with(|| a.partial_cmp(b).unwrap_or(Ordering::Equal)));
    all.dedup_by(|a, b| key(a) == key(b));
    all
}

/// The street pieces in their order, and the place of each.
fn streets<'a>(out: &mut Out<'a>, streets: &'a [PieceStreet]) -> HashMap<&'a Key, u64> {
    let mut order: Vec<(Group, u64, &PieceStreet)> = unique(streets, |s| &s.key)
        .into_iter()
        .map(|s| {
            let (id, part) = part_of(s.key.id());
            let stem = Stem::parse(id);
            (Group { text: stem.is_none(), stem, id, name: &s.name, path: s.path, parts: part.is_some() }, part.unwrap_or(0), s)
        })
        .collect();
    order.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    let groups: Vec<_> = order.chunk_by(|a, b| a.0 == b.0).collect();
    out.number(groups.len() as u64);
    let (mut way, mut node) = (0, 0);
    let mut places = HashMap::new();
    for group in groups {
        let (g, _, _) = &group[0];
        let has = |yes: bool, bit: u64| if yes { bit } else { 0 };
        let again = g.stem.map_or(0, |s| s.again);
        out.number(has(g.text, street::TEXT) | has(g.path, street::PATH) | has(g.parts, street::PARTS) | has(again > 0, street::AGAIN));
        match g.stem {
            Some(stem) => {
                out.signed(stem.way.wrapping_sub(way));
                out.signed(stem.node.wrapping_sub(node));
                (way, node) = (stem.way, stem.node);
                if again > 0 {
                    out.number(again);
                }
            }
            None => out.text(g.id),
        }
        let name = out.name(g.name);
        out.number(name);
        out.number(group.len() as u64);
        let (mut before, mut end) = (0, None);
        for (_, part, s) in group {
            if g.parts {
                out.number(part - before);
                before = *part;
            }
            // the parts of a street follow each other: the point where the last one ended is not written again
            let line: Vec<Point> = s.line.iter().map(|p| step(*p)).collect();
            let joined = end.is_some() && line.first().copied() == end;
            let rest = &line[usize::from(joined)..];
            out.number(rest.len() as u64 * 2 + u64::from(joined));
            rest.iter().for_each(|p| out.point(*p));
            end = line.last().copied();
            places.insert(&s.key, places.len() as u64);
        }
    }
    places
}

pub fn write(piece: &Piece) -> Vec<u8> {
    let mut out = Out { at: step([piece.cell.bounds()[0], piece.cell.bounds()[1]]), ..Out::default() };
    let places = streets(&mut out, &piece.streets);
    let mut houses: Vec<&PieceHouse> = unique(&piece.houses, |h| &h.key);
    houses.sort_by_cached_key(|h| {
        let place = h.street.as_ref().and_then(|s| places.get(s)).copied().unwrap_or(u64::MAX);
        (place, house_of(h.key.id()).unwrap_or((house::TEXT, 0)), h.key.as_str())
    });
    out.number(houses.len() as u64);
    let mut last = (0, 0);
    for h in houses {
        out.house(h, &places, &mut last);
    }
    // the names stand in front of what uses them, but only now all are known
    let mut whole = Out { bytes: HEAD.to_vec(), ..Out::default() };
    whole.text(&piece.engine);
    whole.signed(piece.cell.x.into());
    whole.signed(piece.cell.y.into());
    whole.number(out.names.len() as u64);
    out.names.iter().for_each(|n| whole.text(n));
    whole.bytes.append(&mut out.bytes);
    whole.bytes
}
