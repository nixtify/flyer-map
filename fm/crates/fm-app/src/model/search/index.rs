//! What there is to find, and the finding. An Aktion has tens of thousands of addresses in a few hundred streets, so a [`Part`] holds every
//! word once: a keystroke compares the typed words with the words, and the entries only look up how that went.
use super::{
    natural,
    words::{words, Fit, Word},
    Entry, Kind,
};
use std::{cmp::Ordering, collections::HashMap, ops::Deref, sync::Arc};

/// How many of one kind stand under the best one.
const PER_KIND: usize = 4;

/// Entries with their words.
#[derive(Debug, Default)]
pub struct Part {
    entries: Vec<Entry>,
    lines: Vec<Line>,
    words: Vec<Word>,
    /// The words of all lines one after the other, as places in `words`.
    said: Vec<u32>,
}

/// Where the words of an entry stand in [`Part::said`]: its title from `from`, then what else it is found by, then what only narrows.
#[derive(Clone, Copy, Debug)]
struct Line {
    from: usize,
    also: usize,
    sub: usize,
    end: usize,
}

impl Part {
    pub fn new(entries: Vec<Entry>) -> Part {
        let mut part = Part { lines: Vec::with_capacity(entries.len()), ..Part::default() };
        let mut known: HashMap<String, u32> = HashMap::new();
        for entry in &entries {
            let from = part.said.len();
            let also = part.say(&entry.title, &mut known);
            let sub = part.say(&entry.also, &mut known);
            let end = part.say(&entry.sub, &mut known);
            part.lines.push(Line { from, also, sub, end });
        }
        part.entries = entries;
        part
    }

    /// Adds the words of a text; answers where they end.
    fn say(&mut self, text: &str, known: &mut HashMap<String, u32>) -> usize {
        for word in words(text) {
            let next = self.words.len() as u32;
            let at = *known.entry(word.plain.clone()).or_insert(next);
            if at == next {
                self.words.push(word);
            }
            self.said.push(at);
        }
        self.said.len()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

/// A part that several hold at once; the same one is equal to itself without a look inside.
#[derive(Clone, Debug, Default)]
pub struct Shared(Arc<Part>);

impl Shared {
    pub fn new(entries: Vec<Entry>) -> Shared {
        Shared(Arc::new(Part::new(entries)))
    }
}

impl Deref for Shared {
    type Target = Part;
    fn deref(&self) -> &Part {
        &self.0
    }
}

impl PartialEq for Shared {
    fn eq(&self, other: &Shared) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// How well an entry fits, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// Its whole name.
    Name,
    NameStart,
    WordStart,
    Inside,
    Slip,
}

/// The place of an entry among the others: how well it fits, how far its numbers are off ("5" for a 50), and its kind. What is
/// equal in all of it stands in the order of the names.
type Place = (Rank, u8, Kind);

/// How well a line fits, given how well each typed word fits each word of the part. Every typed word must fit, and one of them the name.
fn rank(said: &[u32], line: Line, fits: &[Vec<Fit>], numbers: &[bool]) -> Option<(Rank, u8)> {
    let title = &said[line.from..line.also];
    let in_name = |(word, fit): (&u32, &Vec<Fit>)| fit[*word as usize];
    if fits.len() <= title.len() {
        let last = fits.len() - 1;
        if title[..last].iter().zip(fits).map(in_name).all(|f| f == Fit::Whole) {
            match (fits[last][title[last] as usize], fits.len() == title.len()) {
                (Fit::Whole, true) => return Some((Rank::Name, 0)),
                (Fit::Whole, false) => return Some((Rank::NameStart, 0)),
                (Fit::Start, _) => return Some((Rank::NameStart, u8::from(numbers[last]))),
                _ => {}
            }
        }
    }
    let best = |words: &[u32], fit: &[Fit]| words.iter().map(|w| fit[*w as usize]).min().unwrap_or(Fit::None);
    let (mut worst, mut begun, mut named) = (Rank::WordStart, 0, false);
    for (fit, number) in fits.iter().zip(numbers) {
        let own = best(&said[line.from..line.sub], fit);
        let rank = match own {
            Fit::Whole | Fit::Start => Rank::WordStart,
            // the line under the name narrows by the start of its words only
            _ if best(&said[line.sub..line.end], fit) <= Fit::Start => Rank::Inside,
            Fit::Inside => Rank::Inside,
            Fit::Slip => Rank::Slip,
            Fit::None => return None,
        };
        named |= own != Fit::None;
        begun += match own {
            Fit::Start => u8::from(*number),
            // the number of the Gebiet ("Ost 1") is not the one of the house
            Fit::None => 2 * u8::from(*number),
            _ => 0,
        };
        worst = worst.max(rank);
    }
    named.then_some((worst, begun))
}

/// What fits a query.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub best: Option<Entry>,
    /// The others kind by kind, the kind with the best one first, at most four of each.
    pub others: Vec<(Kind, Vec<Entry>)>,
}

/// The entries that fit the query. Only the few that are shown are ever sorted or copied.
pub fn find<'a>(parts: impl IntoIterator<Item = &'a Part>, query: &str) -> Found {
    let typed = words(query);
    if typed.is_empty() {
        return Found::default();
    }
    let numbers: Vec<bool> = typed.iter().map(Word::is_number).collect();
    let mut kinds: Vec<(Kind, Vec<(Place, &Entry)>)> = Vec::new();
    for part in parts {
        let fits: Vec<Vec<Fit>> = typed.iter().map(|q| part.words.iter().map(|w| q.fit(w)).collect()).collect();
        for (entry, line) in part.entries.iter().zip(&part.lines) {
            let Some((rank, begun)) = rank(&part.said, *line, &fits, &numbers) else { continue };
            let hit = ((rank, begun, entry.kind), entry);
            match kinds.iter_mut().find(|(kind, _)| *kind == entry.kind) {
                Some((_, top)) => keep(top, hit),
                None => kinds.push((entry.kind, vec![hit])),
            }
        }
    }
    kinds.sort_by(|a, b| before(&a.1[0], &b.1[0]));
    let best = kinds.first_mut().map(|(_, top)| top.remove(0).1.clone());
    let others = kinds
        .into_iter()
        .filter(|(_, top)| !top.is_empty())
        .map(|(kind, top)| (kind, top.into_iter().take(PER_KIND).map(|(_, e)| e.clone()).collect()))
        .collect();
    Found { best, others }
}

fn before(a: &(Place, &Entry), b: &(Place, &Entry)) -> Ordering {
    a.0.cmp(&b.0).then_with(|| natural(&a.1.title, &b.1.title))
}

/// Puts a hit where it belongs among the best of its kind, if it is one of them (the best of all comes out of them, so one more is kept).
fn keep<'a>(top: &mut Vec<(Place, &'a Entry)>, hit: (Place, &'a Entry)) {
    if top.len() > PER_KIND && before(&hit, &top[PER_KIND]) != Ordering::Less {
        return;
    }
    let at = top.partition_point(|t| before(t, &hit) != Ordering::Greater);
    top.insert(at, hit);
    top.truncate(PER_KIND + 1);
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
