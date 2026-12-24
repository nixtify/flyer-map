//! The log a device keeps beyond a page: what the recorder holds goes to the device in chunks of lines, up to [`MOST_BYTES`] and [`KEPT_MS`], the
//! oldest go first. Here is what is written and what has to go; the host only puts, lists and removes texts by key.
//!
//! A chunk grows: it is written again under a new key, which names its page, its place, its newest line and its size. So the keys alone say what
//! there is, and nothing has to be read to keep within the limits.
use crate::{
    breadcrumb::Breadcrumb,
    event::Event,
    memory::{MemoryRecorder, Seen},
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const MOST_BYTES: usize = 1_000_000;
pub const KEPT_MS: u64 = 7 * DAY_MS;
/// Every key begins with this.
pub const PREFIX: &str = "log/";
/// A chunk that has reached this is followed by the next one: what is written again and again stays small.
const CHUNK_BYTES: usize = 32_000;
/// So many chunks a device that takes nothing is offered again and again; older ones are given up, but none before it was offered once.
const WAITING: usize = 4;
/// Of the page before, so many of its newest chunks are read: enough to see how it ended, and quick on any phone.
const READ: usize = 5;
const DAY_MS: u64 = 86_400_000;

/// One line of the kept log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Line {
    /// What follows is from this page (when it started) of this build.
    Page {
        page: u64,
        build: String,
    },
    Event(Event),
    Step(Breadcrumb),
}

impl Line {
    pub fn t(&self) -> u64 {
        match self {
            Line::Page { page, .. } => *page,
            Line::Event(e) => e.t,
            Line::Step(s) => s.t,
        }
    }
}

/// The lines of a chunk; one that cannot be read (cut off, or of another build) is left out.
pub fn lines(chunk: &str) -> Vec<Line> {
    chunk.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// Lines as the text of a chunk.
pub fn text(lines: &[Line]) -> String {
    lines.iter().filter_map(|l| serde_json::to_string(l).ok()).flat_map(|l| [l, "\n".into()]).collect()
}

/// Lines from several places as one log: in order of time (a page before what it recorded), and what was kept in two places once.
pub fn whole(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_by_key(|l| (l.t(), !matches!(l, Line::Page { .. })));
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for line in lines {
        if !out.iter().rev().take_while(|l| l.t() == line.t()).any(|l| *l == line) {
            out.push(line);
        }
    }
    out
}

struct Key {
    page: u64,
    n: u32,
    until: u64,
    bytes: usize,
}

impl Key {
    fn text(&self) -> String {
        format!("{PREFIX}{}-{}-{}-{}", self.page, self.n, self.until, self.bytes)
    }
    fn read(key: &str) -> Option<Key> {
        let mut parts = key.strip_prefix(PREFIX)?.split('-');
        let key =
            Key { page: parts.next()?.parse().ok()?, n: parts.next()?.parse().ok()?, until: parts.next()?.parse().ok()?, bytes: parts.next()?.parse().ok()? };
        parts.next().is_none().then_some(key)
    }
}

/// Which chunks have to go: too old, unreadable, or beyond the size. Asked when a chunk begins; the room it may still grow into is left free.
pub fn surplus(keys: &[String], now: u64) -> Vec<String> {
    let mut left = MOST_BYTES - CHUNK_BYTES;
    // a clock that was wrong for a while must not make a chunk the newest for ever
    let fits_time = |k: &Key| k.until + KEPT_MS >= now && k.until <= now + DAY_MS;
    let (good, mut gone): (Vec<_>, Vec<_>) = keys.iter().map(|k| (k, Key::read(k).filter(fits_time))).partition(|(_, read)| read.is_some());
    let mut good: Vec<(&String, Key)> = good.into_iter().filter_map(|(k, read)| Some((k, read?))).collect();
    good.sort_by_key(|(_, k)| std::cmp::Reverse((k.until, k.page, k.n)));
    for (text, key) in good {
        match left.checked_sub(key.bytes) {
            Some(rest) => left = rest,
            None => {
                left = 0;
                gone.push((text, None));
            }
        }
    }
    gone.into_iter().map(|(k, _)| k.clone()).collect()
}

/// The newest [`READ`] chunks of the page before `page`, oldest first.
pub fn page_before(keys: &[String], page: u64) -> Vec<String> {
    let mut earlier: Vec<(&String, Key)> = keys.iter().filter_map(|k| Some((k, Key::read(k)?))).filter(|(_, k)| k.page < page).collect();
    let last = earlier.iter().map(|(_, k)| k.page).max();
    earlier.retain(|(_, k)| Some(k.page) == last);
    earlier.sort_by_key(|(_, k)| k.n);
    let older = earlier.len().saturating_sub(READ);
    earlier.drain(..older);
    earlier.into_iter().map(|(k, _)| k.clone()).collect()
}

/// The newest chunks that together hold about `bytes`, whichever page they are from.
pub fn newest(keys: &[String], bytes: usize) -> Vec<String> {
    let mut all: Vec<(&String, Key)> = keys.iter().filter_map(|k| Some((k, Key::read(k)?))).collect();
    all.sort_by_key(|(_, k)| std::cmp::Reverse((k.until, k.page, k.n)));
    let mut have = 0;
    all.into_iter()
        .take_while(|(_, k)| {
            let wanted = have < bytes;
            have += k.bytes;
            wanted
        })
        .map(|(k, _)| k.clone())
        .collect()
}

/// One write: put `text` under `key` and take away `gone`, both or neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Put {
    pub key: String,
    pub text: String,
    /// Smaller versions of the same chunk.
    pub gone: Vec<String>,
    /// A new chunk: the moment to ask for the [`surplus`].
    pub begins: bool,
    /// The time of its newest line.
    pub until: u64,
    /// Which chunk of the page.
    n: u32,
}

struct Chunk {
    n: u32,
    text: String,
    until: u64,
    /// So much of the text is known to be on the device.
    safe: usize,
    /// The keys it was put under and that are not known to be gone.
    earlier: Vec<String>,
}

impl Chunk {
    fn new(n: u32, first: &[Line]) -> Chunk {
        let mut c = Chunk { n, text: String::new(), until: 0, safe: 0, earlier: Vec::new() };
        first.iter().for_each(|l| c.add(l));
        c
    }

    fn add(&mut self, line: &Line) {
        self.text.push_str(&text(std::slice::from_ref(line)));
        self.until = self.until.max(line.t());
    }

    fn put(&mut self, page: u64) -> Put {
        let key = Key { page, n: self.n, until: self.until, bytes: self.text.len() }.text();
        // the same once more, when the first time was not confirmed
        self.earlier.retain(|k| *k != key);
        let gone = self.earlier.clone();
        self.earlier.push(key.clone());
        Put { key, text: self.text.clone(), gone, begins: self.safe == 0, until: self.until, n: self.n }
    }
}

/// Gathers what a page recorded into chunks. What is not known to be on the device stays here and is written again.
pub struct Writer {
    head: Line,
    page: u64,
    seen: Seen,
    /// The last one still grows; those before it wait for their confirmation.
    chunks: VecDeque<Chunk>,
}

impl Writer {
    /// `left`: what the page before could not write any more; it goes first.
    pub fn new(page: u64, build: &str, mut left: Vec<Line>) -> Writer {
        let head = Line::Page { page, build: build.to_string() };
        left.push(head.clone());
        Writer { head, page, seen: Seen::default(), chunks: [Chunk::new(0, &left)].into() }
    }

    fn new_lines(&self, recorder: &MemoryRecorder) -> (Vec<Line>, Seen) {
        let (events, steps, seen) = recorder.since(self.seen);
        let mut new: Vec<Line> = events.into_iter().map(Line::Event).chain(steps.into_iter().map(Line::Step)).collect();
        new.sort_by_key(Line::t);
        (new, seen)
    }

    /// Everything recorded that is not known to be on the device.
    pub fn unwritten(&self, recorder: &MemoryRecorder) -> Vec<Line> {
        let mut all: Vec<Line> = self.chunks.iter().flat_map(|c| lines(&c.text[c.safe..])).collect();
        all.extend(self.new_lines(recorder).0);
        all
    }

    /// What to write now, in this order; nothing when everything is on the device.
    pub fn next(&mut self, recorder: &MemoryRecorder) -> Vec<Put> {
        // before the new lines come: what is given up was offered whole
        while self.chunks.len() > WAITING {
            self.chunks.pop_front();
        }
        let (new, seen) = self.new_lines(recorder);
        self.seen = seen;
        for line in &new {
            let full = self.chunks.back().filter(|c| c.text.len() >= CHUNK_BYTES).map(|c| c.n);
            if let Some(n) = full {
                self.chunks.push_back(Chunk::new(n + 1, std::slice::from_ref(&self.head)));
            }
            if let Some(c) = self.chunks.back_mut() {
                c.add(line);
            }
        }
        let page = self.page;
        self.chunks.iter_mut().filter(|c| c.safe < c.text.len()).map(|c| c.put(page)).collect()
    }

    /// Which of the lines set aside elsewhere are still needed there after `put` arrived: the later ones (of another tab, too) and what is not written.
    pub fn still_needed(&self, recorder: &MemoryRecorder, mut aside: Vec<Line>, put: &Put) -> Vec<Line> {
        if !aside.is_empty() {
            let open = self.unwritten(recorder);
            aside.retain(|l| l.t() > put.until || open.contains(l));
        }
        aside
    }

    /// This write is on the device.
    pub fn written(&mut self, put: &Put) {
        if let Some(c) = self.chunks.iter_mut().find(|c| c.n == put.n) {
            c.safe = c.safe.max(put.text.len());
            c.earlier.retain(|k| !put.gone.contains(k));
        }
        while self.chunks.len() > 1 && self.chunks.front().is_some_and(|c| c.safe == c.text.len()) {
            self.chunks.pop_front();
        }
    }
}
