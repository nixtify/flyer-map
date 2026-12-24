//! The log a device keeps: within its limits whatever happens, and complete when it is read again.
use fm_diag::{
    kept::{lines, page_before, surplus, text, whole, Line, Put, Writer, KEPT_MS, MOST_BYTES, PREFIX},
    Event, Level, MemoryRecorder, Recorder,
};
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

const DAY: u64 = 86_400_000;

/// A device: what is kept by key, and a clock.
struct Device {
    kept: BTreeMap<String, String>,
    now: Rc<Cell<u64>>,
}

impl Device {
    fn new() -> Device {
        Device { kept: BTreeMap::new(), now: Rc::new(Cell::new(1_800_000_000_000)) }
    }
    fn recorder(&self) -> MemoryRecorder {
        let now = self.now.clone();
        MemoryRecorder::new(move || now.get())
    }
    fn pass(&self, ms: u64) {
        self.now.set(self.now.get() + ms);
    }
    fn keys(&self) -> Vec<String> {
        self.kept.keys().cloned().collect()
    }
    fn write(&mut self, w: &mut Writer, r: &MemoryRecorder) {
        for put in w.next(r) {
            self.put(&put);
            w.written(&put);
        }
    }
    fn put(&mut self, put: &Put) {
        for k in &put.gone {
            self.kept.remove(k);
        }
        self.kept.insert(put.key.clone(), put.text.clone());
        if put.begins {
            for k in surplus(&self.keys(), self.now.get()) {
                self.kept.remove(&k);
            }
        }
    }
    fn bytes(&self) -> usize {
        self.kept.values().map(String::len).sum()
    }
    fn read(&self, keys: &[String]) -> Vec<Line> {
        keys.iter().flat_map(|k| lines(&self.kept[k])).collect()
    }
}

fn log(r: &MemoryRecorder, message: &str) {
    r.record(Event::new(r.now_ms(), Level::Info, "sync", None, message, &[]));
}

fn messages(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|l| match l {
            Line::Page { build, .. } => format!("[{build}]"),
            Line::Event(e) => e.message.clone(),
            Line::Step(s) => format!("step {}", s.step),
        })
        .collect()
}

#[test]
fn every_line_is_there_once_in_order_and_a_growing_chunk_is_one_text() {
    let mut d = Device::new();
    let r = d.recorder();
    let mut w = Writer::new(d.now.get(), "Version 1", Vec::new());
    assert_eq!(w.next(&r), [], "nothing happened: nothing is written");
    log(&r, "a");
    d.pass(5);
    r.breadcrumb("mark.tap", Some(3));
    d.pass(5);
    log(&r, "b");
    d.write(&mut w, &r);
    d.pass(5);
    log(&r, "c");
    d.write(&mut w, &r);
    assert_eq!(w.next(&r), [], "and nothing twice");
    assert_eq!(d.kept.len(), 1);
    d.pass(1);
    let before = page_before(&d.keys(), d.now.get());
    assert_eq!(messages(&d.read(&before)), ["[Version 1]", "a", "step mark.tap", "b", "c"]);
}

#[test]
fn a_write_that_failed_is_made_good_by_the_next() {
    let mut d = Device::new();
    let r = d.recorder();
    let mut w = Writer::new(d.now.get(), "v", Vec::new());
    log(&r, "a");
    d.write(&mut w, &r);
    log(&r, "b");
    // this one never arrives
    assert_eq!(w.next(&r).len(), 1);
    d.pass(1);
    log(&r, "c");
    d.write(&mut w, &r);
    assert_eq!(messages(&d.read(&d.keys())), ["[v]", "a", "b", "c"]);
}

#[test]
fn never_more_than_a_megabyte_and_the_newest_stay() {
    let mut d = Device::new();
    let text = "keine Antwort vom Server ".repeat(8);
    let mut last = 0;
    // made once: recording is not what is looked at here
    let event = Event::new(0, Level::Info, "sync", None, &text, &[]);
    // sixty pages; the busiest record more at once than fits a chunk
    for page in 0..60 {
        let r = d.recorder();
        let mut w = Writer::new(d.now.get(), "v", Vec::new());
        for _ in 0..5 {
            for _ in 0..=(page % 7) * 30 {
                last += 1;
                r.record(Event { t: r.now_ms(), message: format!("{last} {text}"), ..event.clone() });
                d.pass(10);
            }
            d.write(&mut w, &r);
            assert!(d.bytes() <= MOST_BYTES, "{} bytes", d.bytes());
        }
    }
    assert!(d.bytes() > MOST_BYTES / 2, "{} bytes", d.bytes());
    let mut numbers: Vec<u64> =
        d.read(&d.keys()).iter().filter_map(|l| if let Line::Event(e) = l { e.message.split(' ').next()?.parse().ok() } else { None }).collect();
    numbers.sort_unstable();
    let first = numbers[0];
    assert_eq!(numbers, (first..=last).collect::<Vec<_>>(), "the newest, without a gap");
}

#[test]
fn after_seven_days_and_with_a_wrong_clock_it_goes() {
    let now = 1_800_000_000_000;
    let key = |until: u64| format!("{PREFIX}{until}-0-{until}-100");
    let keys = [key(now - KEPT_MS - 1), key(now - KEPT_MS), key(now), key(now + DAY), key(now + DAY + 1), format!("{PREFIX}altes")];
    let mut gone = surplus(&keys, now);
    gone.sort();
    assert_eq!(gone, [keys[0].clone(), keys[4].clone(), keys[5].clone()]);
}

#[test]
fn the_page_before_is_told_from_older_ones_and_what_it_left_behind_comes_first() {
    let mut d = Device::new();
    for page in ["one", "two"] {
        let r = d.recorder();
        let mut w = Writer::new(d.now.get(), page, vec![Line::Event(Event::new(1, Level::Error, "error", None, "left behind", &[]))]);
        log(&r, page);
        d.write(&mut w, &r);
        d.pass(1000);
    }
    let two = page_before(&d.keys(), d.now.get());
    assert_eq!(messages(&d.read(&two)), ["left behind", "[two]", "two"]);
    assert_eq!(page_before(&d.keys(), 0), Vec::<String>::new());
}

#[test]
fn what_was_kept_in_two_places_is_there_once() {
    let d = Device::new();
    let r = d.recorder();
    let mut w = Writer::new(d.now.get(), "v", Vec::new());
    for m in ["a", "a", "b"] {
        log(&r, m);
        r.breadcrumb(m, None);
        d.pass(1);
    }
    let aside = w.unwritten(&r);
    assert_eq!(lines(&text(&aside)), aside);
    let written = lines(&w.next(&r)[0].text);
    assert_eq!(w.unwritten(&r), []);
    assert_eq!(whole([aside, written.clone()].concat()), written);
}

#[test]
fn a_line_that_was_cut_off_costs_only_itself() {
    let whole = r#"{"t":1,"step":"a"}"#;
    assert_eq!(lines(&format!("{whole}\n{{\"t\":2,\"st\n{whole}\n")).len(), 2);
}
