//! What the pages about Meldungen show, worked out from what the server and the log say.
use super::overview::{clock, date};
use crate::{
    core::meldung::{Art, Bereich, Reported},
    text::t,
};
use fm_diag::{kept::Line, sent::Sent, Finding, Value};
use std::collections::BTreeMap;

/// "Heute, 14:05", "Gestern, 9:30", "21.12., 18:00", in the time zone of the device.
pub fn when(ms: u64, now: u64, offset_min: i64) -> String {
    let day = |ms: u64| ((ms / 60_000) as i64 + offset_min).div_euclid(24 * 60);
    let time = clock(ms, offset_min);
    match day(now) - day(ms) {
        0 => t().meldung_heute(time),
        1 => t().meldung_gestern(time),
        _ => t().meldung_am(date(ms, offset_min), time),
    }
}

/// The first line of what somebody wrote: the headline in the list.
pub fn headline(text: &str) -> String {
    text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string()
}

/// What the list calls one: its first words, or where it hurts when nothing was written, or that there is a picture.
pub fn title(m: &Reported) -> String {
    Some(headline(&m.text)).filter(|h| !h.is_empty()).unwrap_or_else(|| m.bereich.map_or_else(|| t().meldung_screenshot(), bereich))
}

pub fn bereich(b: Bereich) -> String {
    match b {
        Bereich::Karte => t().meldung_bereich_karte(),
        Bereich::Markieren => t().meldung_bereich_markieren(),
        Bereich::Lauf => t().meldung_bereich_lauf(),
        Bereich::Abgleich => t().meldung_bereich_abgleich(),
        Bereich::Einladen => t().meldung_bereich_einladen(),
        Bereich::Anmelden => t().meldung_bereich_anmelden(),
        Bereich::Sonst => t().meldung_bereich_sonst(),
    }
}

/// What the app notices about itself when work can get lost or does not reach the others.
const SERIOUS: [&str; 4] = ["store.failed", "engine.failed", "sync.rejected", "sync.stuck"];

/// Is a fault read before the others? One about syncing or signing in, or one with which the app `noticed` that work is at risk.
pub fn serious(bereich: Option<Bereich>, noticed: &[Finding]) -> bool {
    matches!(bereich, Some(Bereich::Abgleich | Bereich::Anmelden)) || noticed.iter().any(|f| SERIOUS.contains(&f.code.as_str()))
}

/// A log as it was sent; `None` when there is none, or none that can be read.
pub fn read(log: Option<&str>) -> Option<Sent> {
    serde_json::from_str(log?).ok()
}

/// "Version 41" out of all that a build says about itself.
pub fn version(build: &str) -> &str {
    build.split(" · ").next().unwrap_or(build)
}

/// The device in a few words, as a Meldung names it: "Safari 18, iOS · 820×1180".
pub fn geraet(env: &BTreeMap<String, Value>) -> String {
    let get = |k: &str| match env.get(k) {
        Some(Value::Text(s)) if !s.is_empty() => Some(s.as_str()),
        _ => None,
    };
    let what = [get("browser"), get("os")].into_iter().flatten().collect::<Vec<_>>().join(", ");
    [Some(what.as_str()).filter(|w| !w.is_empty()), get("viewport")].into_iter().flatten().collect::<Vec<_>>().join(" · ").chars().take(120).collect()
}

/// Which words find a Meldung.
pub fn words(m: &Reported) -> String {
    let art = match m.art {
        Art::Fehler => t().meldung_fehler(),
        Art::Idee => t().meldung_idee(),
    };
    format!("{art} {} {} {} {}", m.bereich.map(bereich).unwrap_or_default(), m.text, m.geraet, m.version)
}

/// Events and steps of a log in one row, the newest first.
pub fn history(sent: &Sent) -> Vec<Line> {
    let events = sent.report.events.iter().cloned().map(Line::Event);
    let steps = sent.report.breadcrumbs.iter().cloned().map(Line::Step);
    let pages = sent.pages.iter().map(|p| Line::Page { page: p.page, build: p.build.clone() });
    let mut all: Vec<Line> = pages.chain(steps).chain(events).collect();
    all.sort_by_key(|l| std::cmp::Reverse(at(l)));
    all
}

/// From when to when a log tells: also of the faults whose own lines were left out.
pub fn span(sent: &Sent) -> Option<(u64, u64)> {
    let times: Vec<u64> = history(sent).iter().map(at).chain(sent.report.problems.iter().flat_map(|p| [p.first_t, p.last_t])).collect();
    Some((*times.iter().min()?, *times.iter().max()?))
}

pub fn at(line: &Line) -> u64 {
    match line {
        Line::Page { page, .. } => *page,
        Line::Event(e) => e.t,
        Line::Step(s) => s.t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3_600_000;

    #[test]
    fn a_day_is_the_day_of_the_device() {
        // 23:30 UTC is half past midnight one hour east
        let now = 20_000 * 24 * HOUR + HOUR;
        let late = now - HOUR - HOUR / 2;
        assert_eq!(when(late, now, 0), "Gestern, 23:30");
        assert_eq!(when(late, now, 60), "Heute, 00:30");
        assert_eq!(when(now - 49 * HOUR, now, 0), "2.10., 00:00");
    }

    #[test]
    fn what_puts_work_at_risk_is_serious() {
        let noticed = |code: &str| [Finding::new(fm_diag::Level::Warn, code, "x")];
        assert!(serious(Some(Bereich::Abgleich), &[]) && serious(None, &noticed("sync.stuck")));
        assert!(!serious(Some(Bereich::Karte), &noticed("map.slow")) && !serious(None, &[]));
    }

    #[test]
    fn the_headline_is_the_first_line_with_words() {
        assert_eq!(headline("\n  Karte leer \nseit heute"), "Karte leer");
        assert_eq!(headline(""), "");
    }

    #[test]
    fn a_device_in_a_few_words() {
        let mut env = BTreeMap::from([("browser".to_string(), Value::from("Safari 18".to_string())), ("os".into(), Value::from("iOS".to_string()))]);
        assert_eq!(geraet(&env), "Safari 18, iOS");
        env.insert("viewport".into(), Value::from("820×1180".to_string()));
        assert_eq!(geraet(&env), "Safari 18, iOS · 820×1180");
        assert_eq!(geraet(&BTreeMap::new()), "");
    }
}
