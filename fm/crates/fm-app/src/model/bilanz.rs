//! What the pages of the Bilanz say (FEATURES.md W11): the numbers of `fm-bilanz` in words. Pure: the clock on the wall comes in as [`Moment`].
use crate::{
    model::{
        lauf::duration,
        lauffarben::{farbe, NEUTRAL},
        search, words,
    },
    text::t,
};
use fm_bilanz::{most_persons, vergessen, Auswertung, Eintrag, Feed, Groesse, Meldung, Progress, Summe, Verlauf, Zeile};
use fm_domain::{BlattId, Gebiet, GebietId, Lauf, LaufId, LaufTime, World};

const HOUR_MS: f64 = 3_600_000.0;

/// A time as the clock on the wall showed it then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub year: u32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

impl Moment {
    fn same_day(self, other: Self) -> bool {
        (self.year, self.month, self.day) == (other.year, other.month, other.day)
    }
    /// "22.12."
    pub fn tag(self) -> String {
        t().allgemein_tag(self.day, self.month)
    }
    /// "16:05"
    pub fn uhrzeit(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
    /// "2026-12-22 16:05": what every spreadsheet takes for a time.
    pub fn table(self) -> String {
        format!("{}-{:02}-{:02} {}", self.year, self.month, self.day, self.uhrzeit())
    }
}

/// When a Lauf was, with the day unless that is today: "seit 14:05", "22.12., 16:05 bis 18:40", "22.12., 23:10 bis 23.12., 00:40".
pub fn lauf_when(started_at: u64, ended_at: Option<u64>, today: Moment, moment: impl Fn(u64) -> Moment) -> String {
    let begin = moment(started_at);
    match ended_at.map(moment) {
        Some(end) => t().laeufe_von_bis(said(begin, today), said(end, begin)),
        None => t().laeufe_seit(said(begin, today)),
    }
}

/// When a Lauf began, for a line in a list: "22.12.", and the time when that is today.
pub fn lauf_began(started_at: u64, today: Moment, moment: impl Fn(u64) -> Moment) -> String {
    let began = moment(started_at);
    if began.same_day(today) {
        began.uhrzeit()
    } else {
        began.tag()
    }
}

/// The time, with the day unless that is the day of `known`.
fn said(m: Moment, known: Moment) -> String {
    if m.same_day(known) {
        m.uhrzeit()
    } else {
        t().laeufe_tag(m.tag(), m.uhrzeit())
    }
}

/// "1.248"
pub fn number(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(&t().bilanz_tausender());
        }
        out.push(digit);
    }
    out
}

/// "18", and below ten "3,5": more would say more than anybody knows.
fn rough(value: f64) -> String {
    if value >= 9.95 {
        return number(value.round() as u32);
    }
    let tenths = (value * 10.0).round() as u32;
    if tenths.is_multiple_of(10) {
        return (tenths / 10).to_string();
    }
    format!("{}{}{}", tenths / 10, t().allgemein_komma(), tenths % 10)
}

/// "21", the hours of all people together.
pub fn hours(persons_ms: u64) -> String {
    rough(persons_ms as f64 / HOUR_MS)
}

/// "1.248 von 2.400 Häusern"
pub fn stand(progress: &Progress) -> String {
    t().bilanz_von_haeusern(number(progress.settled()), number(progress.houses))
}

/// "1 h 35 min", and "etwa 2 h 00 min" where somebody guessed.
pub fn how_long(time: &LaufTime) -> String {
    // (a number and its unit stay on one line)
    let ran = duration(time.ran).replace(' ', "\u{a0}");
    if time.geschaetzt > 0 {
        t().bilanz_etwa(ran)
    } else {
        ran
    }
}

/// One Gebiet in the feed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FeedRow {
    pub blatt: BlattId,
    pub name: String,
    pub line: String,
    pub percent: Option<u32>,
}

/// The rows of a feed, those still open first; within each, by name. A sub-area stands after its main area.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeedRows {
    pub open: Vec<FeedRow>,
    pub done: Vec<FeedRow>,
}

impl FeedRows {
    /// The rows whose Gebiet fits `query` (all, when it is empty).
    pub fn fitting(mut self, query: &str) -> FeedRows {
        self.open.retain(|row| search::fits(&row.name, query));
        self.done.retain(|row| search::fits(&row.name, query));
        self
    }

    /// The row of the wanted Gebiet, else the first.
    pub fn chosen(&self, wanted: Option<&GebietId>) -> Option<&FeedRow> {
        let mut all = self.open.iter().chain(&self.done);
        all.clone().find(|row| Some(&row.blatt.gebiet) == wanted).or_else(|| all.next())
    }
}

fn laeufe_line(zeile: &Zeile, moment: &impl Fn(u64) -> Moment) -> String {
    match zeile.laeufe.first().and_then(|l| l.ended_at) {
        Some(end) => t().bilanz_zuletzt(t().bilanz_laeufe(zeile.laeufe.len() as u32), moment(end).tag()),
        None if zeile.zurueck > 0 => t().bilanz_laeufe_zurueck(zeile.zurueck as u32),
        None => t().bilanz_noch_kein_lauf(),
    }
}

/// Why there is no number of any Lauf: none has ended yet, or those that did were taken back.
pub fn keiner_zaehlt(zurueck: usize) -> String {
    if zurueck > 0 {
        t().bilanz_laeufe_zurueck(zurueck as u32)
    } else {
        t().bilanz_keine_laeufe()
    }
}

fn feed_row(zeile: &Zeile, haupt: Option<&str>, blatt: BlattId, moment: &impl Fn(u64) -> Moment) -> FeedRow {
    let known = match &zeile.stand {
        Some(p) if zeile.mindestens => Some(t().bilanz_mindestens(stand(p))),
        _ if zeile.gemeldet.is_some() => Some(t().bilanz_gemeldet()),
        Some(_) => None,
        None if zeile.gebiet.map.is_none() => Some(t().bilanz_karte_fehlt()),
        None => Some(t().bilanz_stand_fehlt()),
    };
    let parts = [
        haupt.map(|name| t().bilanz_teil_von(name)),
        known,
        Some(zeile.unterwegs.map_or_else(|| laeufe_line(zeile, moment), |n| t().bilanz_laeuft(t().allgemein_personen(u32::from(n))))),
    ];
    let line = parts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    FeedRow { blatt, name: zeile.gebiet.name.clone(), line, percent: zeile.stand.map(|p| p.percent()).or(zeile.gemeldet.map(|_| 100)) }
}

/// How large that is: "12,4 km Straßen · 1,82 km²". Only the ground where the streets were not counted.
pub fn groesse(groesse: &Groesse) -> String {
    // (a number stays with its unit where the line breaks)
    let whole = |said: String| said.replace(' ', "\u{a0}");
    let streets = groesse.streets_m.map(|m| t().bilanz_strassen(whole(words::metres(m as f64))));
    [streets, Some(whole(words::ground(groesse.area_m2)))].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// How far all are together. One Gebiet that is only known to be so far at least makes the sum so too.
pub fn feed_line(feed: &Feed) -> String {
    let line = stand(&feed.gesamt);
    if feed.gebiete.iter().any(|z| z.mindestens) {
        t().bilanz_mindestens(line)
    } else {
        line
    }
}

pub fn feed_rows(feed: &Feed, aufgabe: fm_domain::Aufgabe, moment: impl Fn(u64) -> Moment) -> FeedRows {
    let mut rows = FeedRows::default();
    let mut put = |zeile: &Zeile, haupt: Option<&str>| {
        let Some(blatt) = zeile.gebiet.blatt(aufgabe) else { return };
        let done = zeile.gemeldet.is_some() || zeile.stand.is_some_and(|p| p.percent() == 100);
        let row = feed_row(zeile, haupt, blatt, &moment);
        if done { &mut rows.done } else { &mut rows.open }.push(row);
    };
    let by_name = |zeilen: &[Zeile]| {
        let mut order: Vec<usize> = (0..zeilen.len()).collect();
        order.sort_by_cached_key(|i| (zeilen[*i].gebiet.name.to_lowercase(), zeilen[*i].gebiet.id.clone()));
        order
    };
    for i in by_name(&feed.gebiete) {
        let main = &feed.gebiete[i];
        put(main, None);
        by_name(&main.teile).into_iter().for_each(|i| put(&main.teile[i], Some(&main.gebiet.name)));
    }
    rows
}

/// One ended Lauf in the feed by day.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LaufRow {
    pub lauf: LaufId,
    pub blatt: BlattId,
    /// The Gebiet it was in.
    pub name: String,
    /// The day it ended: "Heute", "22.12.".
    pub tag: String,
    pub line: String,
    pub houses: u32,
}

/// The Gebiet the feed of a desktop begins with: one somebody is out in, else the one of the latest Lauf.
pub fn lately(feed: &Feed) -> Option<GebietId> {
    let mut all = feed.gebiete.iter().flat_map(|main| std::iter::once(main).chain(&main.teile));
    let out = all.find(|z| z.unterwegs.is_some()).map(|z| z.gebiet);
    out.or_else(|| feed.laeufe().first().map(|(gebiet, _)| *gebiet)).map(|gebiet| gebiet.id.clone())
}

/// The feed by day: every ended Lauf that counts, the latest first.
pub fn lauf_rows(feed: &Feed, today: Moment, moment: impl Fn(u64) -> Moment) -> Vec<LaufRow> {
    let row = |(gebiet, lauf): (&Gebiet, &Lauf)| {
        let end = lauf.ended_at?;
        let day = moment(end);
        Some(LaufRow {
            lauf: lauf.id.clone(),
            blatt: lauf.blatt.clone(),
            name: gebiet.name.clone(),
            tag: if day.same_day(today) { t().bilanz_heute() } else { day.tag() },
            line: named(&lauf.name, persons_and_time(most_persons(lauf, end), &lauf.time(end), vergessen(lauf))),
            houses: lauf.houses,
        })
    };
    feed.laeufe().into_iter().filter_map(row).collect()
}

/// "3 Personen · 1 h 35 min"
fn persons_and_time(persons: u16, time: &LaufTime, vergessen: bool) -> String {
    let time = if vergessen { t().bilanz_vergessen() } else { how_long(time) };
    format!("{} · {}", t().allgemein_personen(u32::from(persons)), time)
}

/// The line of a Lauf with its name in front, if it has one: "Samstagsrunde · 3 Personen · 1 h 35 min"
fn named(name: &Option<String>, line: String) -> String {
    name.iter().cloned().chain([line]).collect::<Vec<_>>().join(" · ")
}

/// One point of the timeline.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Punkt {
    /// `None`: what was settled in no Lauf.
    pub lauf: Option<LaufId>,
    pub under_way: bool,
    /// It was taken back: it is told of, and counts nowhere.
    pub zurueck: bool,
    pub title: String,
    pub line: String,
    /// "+12 %"; `None` while the marks are not on the device.
    pub plus: Option<String>,
    pub houses: u32,
    /// The colour of what it settled ([`super::lauffarben`]).
    pub farbe: u8,
}

fn plus(percent: u32, houses: u32) -> String {
    if percent == 0 && houses > 0 {
        return t().bilanz_unter_eins();
    }
    t().bilanz_plus(percent)
}

fn punkt(e: &Eintrag, farbe: u8, held: bool, today: Moment, moment: &impl Fn(u64) -> Moment) -> Punkt {
    let begin = moment(e.started_at);
    let title = if e.under_way { t().bilanz_laeuft_seit(said(begin, today)) } else { t().bilanz_beginn(begin.tag(), begin.uhrzeit()) };
    let houses = e.anteil.done + e.anteil.nope;
    let line = named(&e.name, persons_and_time(e.persons, &e.time, e.vergessen));
    Punkt {
        lauf: Some(e.lauf.clone()),
        under_way: e.under_way,
        zurueck: e.zurueck,
        title,
        line: if e.zurueck { format!("{line} · {}", t().laeufe_zurueck()) } else { line },
        plus: (held && !e.zurueck).then(|| plus(e.anteil.percent, houses)),
        houses,
        // (it settled nothing the map could show in its colour)
        farbe: if e.zurueck { NEUTRAL } else { farbe },
    }
}

/// The word that the whole Gebiet is done, with the houses it settled.
fn meldung(m: &Meldung, held: bool, moment: &impl Fn(u64) -> Moment) -> Punkt {
    let at = moment(m.at);
    let geschaetzt = LaufTime { ran: m.geschaetzt, geschaetzt: m.geschaetzt, ..LaufTime::default() };
    let time = (m.geschaetzt > 0).then(|| how_long(&geschaetzt));
    let line = [Some(t().bilanz_gemeldet()), time].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let plus = held.then(|| plus(m.anteil.percent, m.anteil.done));
    Punkt { lauf: None, under_way: false, zurueck: false, title: t().bilanz_beginn(at.tag(), at.uhrzeit()), line, plus, houses: m.anteil.done, farbe: NEUTRAL }
}

/// The colour of every Lauf, oldest first.
fn farben(verlauf: &Verlauf) -> impl DoubleEndedIterator<Item = u8> + ExactSizeIterator {
    let all = verlauf.eintraege.len();
    (0..all).map(move |i| farbe(i, all))
}

/// The parts of the bar, oldest first, in whole percent and with their colour: every Lauf, then what no Lauf did, then what the word settled that all
/// is done.
pub fn teile(verlauf: &Verlauf) -> Vec<(u32, u8)> {
    let laeufe = verlauf.eintraege.iter().map(|e| e.anteil.percent).zip(farben(verlauf));
    let rest = [verlauf.uebrige.percent].into_iter().chain(verlauf.meldung.map(|m| m.anteil.percent)).map(|p| (p, NEUTRAL));
    laeufe.chain(rest).filter(|(percent, _)| *percent > 0).collect()
}

/// The timeline, newest first (nothing runs any more in what was said to be done, so that word is the newest); what no Lauf did stands at its foot.
/// `held`: the marks are on the device, so the shares are known.
pub fn punkte(verlauf: &Verlauf, held: bool, today: Moment, moment: impl Fn(u64) -> Moment) -> Vec<Punkt> {
    let farben = farben(verlauf);
    let laeufe = verlauf.eintraege.iter().zip(farben).rev().map(|(e, farbe)| punkt(e, farbe, held, today, &moment));
    let mut all: Vec<Punkt> = verlauf.meldung.iter().map(|m| meldung(m, held, &moment)).chain(laeufe).collect();
    let rest = verlauf.uebrige.done + verlauf.uebrige.nope;
    if held && rest > 0 {
        let plus = Some(plus(verlauf.uebrige.percent, rest));
        all.push(Punkt {
            lauf: None,
            under_way: false,
            zurueck: false,
            title: t().bilanz_ohne_lauf(),
            line: String::new(),
            plus,
            houses: rest,
            farbe: NEUTRAL,
        });
    }
    all
}

/// One Gruppe or one Gebiet in the comparison.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Vergleich {
    pub name: String,
    pub line: String,
    /// Houses per hour of a person; `None`: too little time to say.
    pub pace: Option<String>,
}

fn vergleich(name: String, summe: &Summe) -> Vergleich {
    let basis = &summe.basis;
    let houses = t().allgemein_haeuser(basis.houses);
    let counted = t().bilanz_basis(houses, t().bilanz_stunden(hours(basis.persons)), t().bilanz_laeufe(basis.laeufe));
    let forgotten = (summe.vergessene > 0).then(|| t().bilanz_vergessene(summe.vergessene));
    let line = match forgotten {
        Some(forgotten) if basis.laeufe == 0 => forgotten,
        Some(forgotten) => format!("{counted} · {forgotten}"),
        None => counted,
    };
    let pace = summe.houses_per_hour().map(rough);
    Vergleich { name, line, pace: if basis.geschaetzte > 0 { pace.map(|p| t().bilanz_ungefaehr(p)) } else { pace } }
}

fn sorted(mut rows: Vec<Vergleich>) -> Vec<Vergleich> {
    rows.sort_by_cached_key(|row| row.name.to_lowercase());
    rows
}

/// By name, not by pace: this is for planning, no contest.
pub fn gruppen(auswertung: &Auswertung, world: &World) -> Vec<Vergleich> {
    let name = |id: &Option<_>| match id.as_ref().and_then(|id| world.gruppen.get(id)) {
        Some(held) => held.value.name.clone(),
        None => t().gebiete_ohne_gruppe(),
    };
    sorted(auswertung.gruppen.iter().map(|(id, summe)| vergleich(name(id), summe)).collect())
}

pub fn gebiete(auswertung: &Auswertung, world: &World) -> Vec<Vergleich> {
    let name = |id| world.gebiete.get(id).map_or_else(|| t().bilanz_geloeschtes_gebiet(), |held| held.value.name.clone());
    sorted(auswertung.gebiete.iter().map(|(id, summe)| vergleich(name(id), summe)).collect())
}

#[cfg(test)]
#[path = "bilanz_tests.rs"]
mod tests;
