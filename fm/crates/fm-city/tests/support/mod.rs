//! Writes a small extract: the few fields of the format (https://wiki.openstreetmap.org/wiki/PBF_Format) the tests need, unpacked blobs.
use std::path::Path;

pub type Tags = &'static [(&'static str, &'static str)];

/// id, ways with their role, tags
pub type Relation = (i64, Vec<(i64, &'static str)>, Tags);

#[derive(Default)]
pub struct Town {
    /// id, place, tags
    pub nodes: Vec<(i64, [f64; 2], Tags)>,
    /// id, nodes, tags
    pub ways: Vec<(i64, Vec<i64>, Tags)>,
    pub relations: Vec<Relation>,
}

fn varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
fn zigzag(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}
fn number(out: &mut Vec<u8>, field: u64, n: u64) {
    varint(out, field << 3);
    varint(out, n);
}
fn bytes(out: &mut Vec<u8>, field: u64, b: &[u8]) {
    varint(out, field << 3 | 2);
    varint(out, b.len() as u64);
    out.extend_from_slice(b);
}
fn packed(out: &mut Vec<u8>, field: u64, numbers: impl Iterator<Item = u64>) {
    let mut all = Vec::new();
    numbers.for_each(|n| varint(&mut all, n));
    bytes(out, field, &all);
}
fn steps(numbers: impl Iterator<Item = i64>) -> impl Iterator<Item = u64> {
    let mut last = 0;
    numbers.map(move |n| zigzag(n - std::mem::replace(&mut last, n)))
}

#[derive(Default)]
struct Texts(Vec<&'static str>);
impl Texts {
    fn of(&mut self, text: &'static str) -> u64 {
        let place = self.0.iter().position(|t| *t == text).unwrap_or_else(|| {
            self.0.push(text);
            self.0.len() - 1
        });
        place as u64
    }
    fn tags(&mut self, out: &mut Vec<u8>, tags: Tags) {
        packed(out, 2, tags.iter().map(|t| self.of(t.0)));
        packed(out, 3, tags.iter().map(|t| self.of(t.1)));
    }
}

fn blob(file: &mut Vec<u8>, kind: &str, content: &[u8]) {
    let mut blob = Vec::new();
    bytes(&mut blob, 1, content);
    let mut header = Vec::new();
    bytes(&mut header, 1, kind.as_bytes());
    number(&mut header, 3, blob.len() as u64);
    file.extend((header.len() as u32).to_be_bytes());
    file.extend(header);
    file.extend(blob);
}

impl Town {
    /// `area`: west, south, east, north; `at`: seconds since 1970.
    pub fn write(&self, path: &Path, area: Option<[f64; 4]>, at: Option<i64>) {
        let mut header = Vec::new();
        if let Some([west, south, east, north]) = area {
            let mut b = Vec::new();
            for (field, x) in [(1, west), (2, east), (3, north), (4, south)] {
                number(&mut b, field, zigzag((x * 1e9).round() as i64));
            }
            bytes(&mut header, 1, &b);
        }
        bytes(&mut header, 4, b"OsmSchema-V0.6");
        if let Some(at) = at {
            number(&mut header, 32, at as u64);
        }
        let mut texts = Texts(vec![""]);
        let mut group = Vec::new();
        for (id, place, tags) in &self.nodes {
            let mut n = Vec::new();
            number(&mut n, 1, zigzag(*id));
            texts.tags(&mut n, tags);
            number(&mut n, 8, zigzag((place[1] * 1e7).round() as i64));
            number(&mut n, 9, zigzag((place[0] * 1e7).round() as i64));
            bytes(&mut group, 1, &n);
        }
        for (id, nodes, tags) in &self.ways {
            let mut w = Vec::new();
            number(&mut w, 1, *id as u64);
            texts.tags(&mut w, tags);
            packed(&mut w, 8, steps(nodes.iter().copied()));
            bytes(&mut group, 3, &w);
        }
        for (id, ways, tags) in &self.relations {
            let mut r = Vec::new();
            number(&mut r, 1, *id as u64);
            texts.tags(&mut r, tags);
            packed(&mut r, 8, ways.iter().map(|w| texts.of(w.1)));
            packed(&mut r, 9, steps(ways.iter().map(|w| w.0)));
            packed(&mut r, 10, ways.iter().map(|_| 1));
            bytes(&mut group, 4, &r);
        }
        let mut table = Vec::new();
        texts.0.iter().for_each(|t| bytes(&mut table, 1, t.as_bytes()));
        let mut block = Vec::new();
        bytes(&mut block, 1, &table);
        bytes(&mut block, 2, &group);
        let mut file = Vec::new();
        blob(&mut file, "OSMHeader", &header);
        blob(&mut file, "OSMData", &block);
        std::fs::write(path, file).unwrap();
    }
}
