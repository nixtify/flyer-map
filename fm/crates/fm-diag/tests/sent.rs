//! The report that goes with a Meldung: small enough for the server, and what it leaves out is the oldest.
use fm_diag::{
    kept::Line,
    sent::{sent, Sent},
    Breadcrumb, Event, Level, MemoryRecorder, Recorder, Report,
};
use std::collections::BTreeMap;

fn event(t: u64, level: Level, message: &str) -> Event {
    Event::new(t, level, "sync", Some("sync.x"), message, &[])
}

fn now() -> Report {
    let r = MemoryRecorder::new(|| 10_000);
    r.record(event(9_000, Level::Error, "now"));
    r.breadcrumb("mark.tap", Some(2));
    r.report("Version 2", BTreeMap::new(), Vec::new())
}

fn read(text: &str) -> Sent {
    serde_json::from_str(text).unwrap()
}

#[test]
fn it_holds_the_earlier_pages_too_and_nothing_twice() {
    let kept = vec![
        Line::Page { page: 1, build: "Version 1".into() },
        Line::Event(event(2, Level::Error, "before")),
        Line::Step(Breadcrumb { t: 3, step: "menu".into(), n: None }),
        Line::Page { page: 8_000, build: "Version 2".into() },
        // the page now writes along: this one is in both
        Line::Event(event(9_000, Level::Error, "now")),
    ];
    let s = read(&sent(now(), kept, 200_000).unwrap());
    assert_eq!(s.report.events.iter().map(|e| e.message.as_str()).collect::<Vec<_>>(), ["before", "now"]);
    assert_eq!(s.report.breadcrumbs.iter().map(|b| b.step.as_str()).collect::<Vec<_>>(), ["menu", "mark.tap"]);
    assert_eq!(s.pages.iter().map(|p| (p.page, p.build.as_str())).collect::<Vec<_>>(), [(1, "Version 1"), (8_000, "Version 2")]);
    assert_eq!((s.report.problems[0].count, s.report.problems[0].first_t), (2, 2), "the problems are those of the whole log");
    assert_eq!(s.report.events_dropped, 0);
}

#[test]
fn it_is_never_larger_than_allowed_and_leaves_out_the_oldest() {
    let long = "ä\"".repeat(100);
    let one = event(0, Level::Warn, &long);
    let kept: Vec<Line> = (0..3_000).map(|n| Line::Event(Event { t: n, message: format!("{n} {long}"), ..one.clone() })).collect();
    for most in [5_000, 50_000, 200_000] {
        let text = sent(now(), kept.clone(), most).unwrap();
        assert!(text.len() <= most && text.len() > most - 1_000, "{} of {most}", text.len());
        let s = read(&text);
        let there = s.report.events.len() as u64;
        assert_eq!(s.report.events_dropped, 3_001 - there);
        assert_eq!(s.report.events[0].t, 3_001 - there, "without a gap up to now");
        assert_eq!(s.report.problems[0].count, 3_001);
    }
    // also when no line fits: what is left out is counted, and the counts take room
    for most in 0..1_500 {
        assert!(sent(now(), kept[2_800..].to_vec(), most).is_none_or(|t| t.len() <= most), "{most}");
    }
    assert_eq!(sent(now(), kept, 100), None);
}
