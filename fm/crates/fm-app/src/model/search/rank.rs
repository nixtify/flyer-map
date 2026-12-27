//! What comes first: how well something fits the words typed, and the best of it kind by kind.
use super::{
    natural,
    words::{words, Fit, Word},
    Entry, Kind,
};
use std::cmp::Ordering;

/// How many of one kind stand under the best one.
pub const PER_KIND: usize = 4;

/// How well something fits, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// Its whole name.
    Name,
    NameStart,
    WordStart,
    Inside,
    Slip,
}

/// How well something fits, and how far its numbers are off ("5" for a 50). The least is the best.
pub type Fitness = (Rank, u8);

/// The words of something that can be found (`W` stands for one): its name, what else it is found by, and what only narrows.
#[derive(Clone, Copy, Debug)]
pub struct Line<'a, W> {
    pub name: &'a [W],
    pub also: &'a [W],
    pub narrow: &'a [W],
}

/// The words typed; there is at least one.
#[derive(Clone, Debug)]
pub struct Typed {
    pub words: Vec<Word>,
    numbers: Vec<bool>,
}

impl Typed {
    pub fn new(query: &str) -> Option<Typed> {
        let words = words(query);
        let numbers = words.iter().map(Word::is_number).collect();
        (!words.is_empty()).then_some(Typed { words, numbers })
    }

    /// How well a line fits, given how well the n-th typed word fits a word of it. Every typed word must fit, and one of them the name.
    pub fn rank<W>(&self, line: Line<'_, W>, fit: impl Fn(usize, &W) -> Fit) -> Option<Fitness> {
        let last = self.words.len() - 1;
        if let Some((ends, begins)) = line.name.get(..=last).and_then(|name| name.split_last()) {
            if begins.iter().enumerate().all(|(n, w)| fit(n, w) == Fit::Whole) {
                match (fit(last, ends), line.name.len() == last + 1) {
                    (Fit::Whole, true) => return Some((Rank::Name, 0)),
                    (Fit::Whole, false) => return Some((Rank::NameStart, 0)),
                    (Fit::Start, _) => return Some((Rank::NameStart, u8::from(self.numbers[last]))),
                    _ => {}
                }
            }
        }
        let best = |n: usize, words: &[W]| words.iter().map(|w| fit(n, w)).min().unwrap_or(Fit::None);
        let (mut worst, mut begun, mut named) = (Rank::WordStart, 0, false);
        for (n, number) in self.numbers.iter().enumerate() {
            let own = best(n, line.name).min(best(n, line.also));
            let rank = match own {
                Fit::Whole | Fit::Start => Rank::WordStart,
                // the line under the name narrows by the start of its words only
                _ if best(n, line.narrow) <= Fit::Start => Rank::Inside,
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

    /// How well an entry fits.
    pub fn fitness(&self, known: &Known) -> Option<Fitness> {
        self.rank(Line { name: &known.name, also: &known.also, narrow: &known.narrow }, |n, w| self.words[n].fit(w))
    }
}

/// An entry with its words, taken apart once and not with every key.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub entry: Entry,
    name: Vec<Word>,
    also: Vec<Word>,
    narrow: Vec<Word>,
}

impl From<Entry> for Known {
    fn from(entry: Entry) -> Known {
        Known { name: words(&entry.title), also: words(&entry.also), narrow: words(&entry.sub), entry }
    }
}

/// What fits a query.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub best: Option<Entry>,
    /// The others kind by kind, the kind with the best one first, at most [`PER_KIND`] of each.
    pub others: Vec<(Kind, Vec<Entry>)>,
}

/// The entries that fit the query. `more` fit it already, as well as they say (`super::super::addresses`).
pub fn find(entries: &[Known], query: &str, more: Vec<(Fitness, Entry)>) -> Found {
    let Some(typed) = Typed::new(query) else { return Found::default() };
    let mut kinds: Vec<(Kind, Vec<Hit>)> = Vec::new();
    let small = entries.iter().filter_map(|e| Some((typed.fitness(e)?, &e.entry)));
    for hit in small.chain(more.iter().map(|(fitness, e)| (*fitness, e))) {
        match kinds.iter_mut().find(|(kind, _)| *kind == hit.1.kind) {
            Some((_, top)) => keep(top, hit),
            None => kinds.push((hit.1.kind, vec![hit])),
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

type Hit<'a> = (Fitness, &'a Entry);

/// What fits as well stands in the order of the kinds, then of the names.
fn before(a: &Hit, b: &Hit) -> Ordering {
    (a.0, a.1.kind).cmp(&(b.0, b.1.kind)).then_with(|| natural(&a.1.title, &b.1.title))
}

/// Puts a hit where it belongs among the best of its kind, if it is one of them (the best of all comes out of them, so one more is kept).
fn keep<'a>(top: &mut Vec<Hit<'a>>, hit: Hit<'a>) {
    if top.len() > PER_KIND && before(&hit, &top[PER_KIND]) != Ordering::Less {
        return;
    }
    let at = top.partition_point(|t| before(t, &hit) != Ordering::Greater);
    top.insert(at, hit);
    top.truncate(PER_KIND + 1);
}

#[cfg(test)]
#[path = "rank_tests.rs"]
mod tests;
