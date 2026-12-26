//! How a Gebiet got as far as it is in one task: one entry per Lauf, with its share. Which Lauf a house counts for the mark on it says itself, so the
//! shares are the progress taken apart, also after corrections: a house that was marked again counts for the later Lauf only.
use crate::{counts_until, most_persons, stand, stand::shares, vergessen, Progress};
use fm_domain::{BlattId, EntityKind, GruppeId, Lauf, LaufId, LaufStatus, LaufTime, Sheet, Status, World};
use std::collections::BTreeMap;

/// The houses that stand settled by one entry, and what part of the Gebiet that is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Anteil {
    pub done: u32,
    pub nope: u32,
    /// Whole percent. Those of a [`Verlauf`] add up to its progress; a few houses in a large Gebiet may be 0.
    pub percent: u32,
}

/// One Lauf in the history. (Whoever opened it or was in it is not said: more people see the history than know each other.)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eintrag {
    pub lauf: LaufId,
    /// A Sonderänderung: put right by somebody alone, outside every Lauf. Its time and people say nothing and are not shown.
    pub sonder: bool,
    /// Houses that are open again since this Sonderänderung: they are part of what it did and of no share.
    pub reopened: u32,
    /// Houses it set to "Später": the same.
    pub later: u32,
    pub gruppe: Option<GruppeId>,
    pub started_at: u64,
    /// Until when it counts ([`counts_until`]): nobody's forgotten Lauf lasted until the evening.
    pub until: u64,
    pub under_way: bool,
    pub time: LaufTime,
    /// It was most likely forgotten ([`crate::vergessen`]): its time says nothing.
    pub vergessen: bool,
    /// The most who were out at once.
    pub persons: u16,
    pub anteil: Anteil,
}

/// That somebody said of the whole Gebiet that it is done, and what that settled: the houses nobody had marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meldung {
    pub at: u64,
    /// How long it took, by somebody's guess (ms; 0: nobody said).
    pub geschaetzt: u64,
    pub anteil: Anteil,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verlauf {
    pub stand: Progress,
    /// Oldest first.
    pub eintraege: Vec<Eintrag>,
    pub meldung: Option<Meldung>,
    /// Settled in no Lauf this device knows of here: marks from before there were Läufe, marks that came from another Gebiet, a Lauf that was deleted
    /// or that is somebody else's private one.
    pub uebrige: Anteil,
}

/// The history of one sheet at `now`; `houses` is how many the Gebiet has.
pub fn verlauf(world: &World, blatt: &BlattId, sheet: &Sheet, houses: u32, now: u64) -> Verlauf {
    let mut laeufe: Vec<&Lauf> = world.laeufe.values().filter(|l| l.blatt == *blatt && !l.changed_nothing()).collect();
    laeufe.sort_by_key(|l| (l.started_at, &l.id));
    let place: BTreeMap<&LaufId, usize> = laeufe.iter().enumerate().map(|(i, l)| (&l.id, i)).collect();
    // one more than there are Läufe: the rest
    let mut anteile = vec![Anteil::default(); laeufe.len() + 1];
    let mut unsettled = vec![(0, 0); laeufe.len() + 1];
    for (_, mark) in sheet.live_marks().filter(|(key, _)| key.kind() == Some(EntityKind::House)) {
        let at = mark.lauf.as_ref().and_then(|l| place.get(l)).copied().unwrap_or(laeufe.len());
        let anteil = &mut anteile[at];
        match mark.status {
            Status::Completed => anteil.done += 1,
            Status::NotDeliverable => anteil.nope += 1,
            Status::Open => unsettled[at].0 += 1,
            Status::Later => unsettled[at].1 += 1,
        }
    }
    let fertig = world.fertig.get(blatt);
    let tally = sheet.tally();
    let stand = stand(world, blatt, &tally, houses);
    if fertig.is_some() {
        // what that word settled: what the marks had not
        anteile.push(Anteil { done: stand.settled() - Progress::of(&tally, houses).settled(), ..Anteil::default() });
    }
    let settled: Vec<u32> = anteile.iter().map(|a| a.done + a.nope).collect();
    for (anteil, percent) in anteile.iter_mut().zip(shares(&settled, houses)) {
        anteil.percent = percent;
    }
    let meldung = fertig.and_then(|f| Some(Meldung { at: f.at, geschaetzt: f.geschaetzt, anteil: anteile.pop()? }));
    let uebrige = anteile.pop().unwrap_or_default();
    let eintrag = |((lauf, anteil), (reopened, later)): ((&Lauf, Anteil), (u32, u32))| Eintrag {
        lauf: lauf.id.clone(),
        sonder: lauf.sonder,
        reopened: if lauf.sonder { reopened } else { 0 },
        later: if lauf.sonder { later } else { 0 },
        gruppe: lauf.gruppe.clone(),
        started_at: lauf.started_at,
        until: counts_until(lauf, now),
        under_way: lauf.status == LaufStatus::Active,
        time: lauf.time(now),
        vergessen: vergessen(lauf),
        persons: most_persons(lauf, now),
        anteil,
    };
    Verlauf { stand, meldung, eintraege: laeufe.into_iter().zip(anteile).zip(unsettled).map(eintrag).collect(), uebrige }
}
