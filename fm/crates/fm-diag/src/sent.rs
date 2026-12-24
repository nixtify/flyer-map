//! The report that goes with a Meldung: what the page knows about itself now, and as much of the kept log as fits.
use crate::{
    breadcrumb::Breadcrumb,
    event::Event,
    kept::{whole, Line},
    report::{problems_of, Report},
};
use serde::{Deserialize, Serialize};

/// A page the log tells about: when it started, of which build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub page: u64,
    pub build: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    pub pages: Vec<Page>,
    #[serde(flatten)]
    pub report: Report,
}

/// `report` with the lines of the `kept` log, as JSON of at most `most` bytes. The oldest lines are left out and counted; the problems count all of
/// them. `None`: not even the report without any line is that small.
pub fn sent(mut report: Report, kept: Vec<Line>, most: usize) -> Option<String> {
    let events = std::mem::take(&mut report.events).into_iter().map(Line::Event);
    let steps = std::mem::take(&mut report.breadcrumbs).into_iter().map(Line::Step);
    let lines = whole(kept.into_iter().chain(events).chain(steps).collect());
    report.problems = problems_of(lines.iter().filter_map(|l| if let Line::Event(e) = l { Some(e) } else { None }));
    // the counts of what is left out grow while lines are left out: room for the largest they can get
    let mut out = Sent { pages: Vec::new(), report };
    let room = most.checked_sub(serde_json::to_string(&out).ok()?.len() + 40)?;
    let mut used = 0;
    let (mut events, mut steps): (Vec<Event>, Vec<Breadcrumb>) = (Vec::new(), Vec::new());
    for line in lines.into_iter().rev() {
        let size = serde_json::to_string(&line).ok()?.len() + 1;
        // once one is left out, all older ones are: a log with holes would tell a wrong story
        used = if used + size > room { usize::MAX / 2 } else { used + size };
        let fits = used <= room;
        match line {
            Line::Page { page, build } if fits => out.pages.push(Page { page, build }),
            Line::Page { .. } => {}
            Line::Event(e) if fits => events.push(e),
            Line::Event(_) => out.report.events_dropped += 1,
            Line::Step(s) if fits => steps.push(s),
            Line::Step(_) => out.report.breadcrumbs_dropped += 1,
        }
    }
    out.pages.reverse();
    events.reverse();
    steps.reverse();
    out.report.events = events;
    out.report.breadcrumbs = steps;
    serde_json::to_string(&out).ok()
}
