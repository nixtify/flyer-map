//! Random people sending random commands (fixed seeds). After every command the state must still make sense, a refused command must have changed
//! nothing, and in the end the events alone, applied to an empty state, must give the same state: the log is the state.
mod support;

use fm_domain::{apply_event, Art, Aufgabe, BlattId, GebietId, Key, LaufStatus, Sheet, Status, Verdict, World};
use std::collections::{BTreeMap, BTreeSet};
use support::*;

/// What must hold of every state the rules can produce.
fn check(b: &Bench) {
    let live = |id: &GebietId| b.world.gebiet(id);
    for held in b.world.gebiete.values().filter(|h| !h.deleted) {
        let g = &held.value;
        if let Some(group) = &g.gruppe {
            assert!(g.art == Art::Austeilen && b.world.gruppe(group).is_some(), "{} belongs to a Gruppe that is there", g.id);
        }
        if let Some(group) = g.zuteilung(Aufgabe::Einsammeln) {
            assert!(b.world.gruppe(group).is_some(), "{} is collected in by a Gruppe that is there", g.id);
        }
        if let Some(parent) = &g.parent {
            assert!(g.art == Art::Abholen && live(parent).is_some_and(|p| p.art == Art::Abholen && p.parent.is_none()), "{} lies in a live main area", g.id);
        }
    }
    assert!(b.world.fertig.keys().all(|blatt| live(&blatt.gebiet).is_some_and(|g| g.aufgabe(blatt).is_some())), "what is done is a sheet that is there");
    for who in crowd().iter().map(|c| &c.principal).filter(|who| **who != admin().principal) {
        assert!(b.world.laeufe.values().filter(|l| l.is_dabei(who)).count() <= 1, "{who} collects in one Gebiet at a time");
    }
    for lauf in b.world.laeufe.values() {
        let counted = b.sheets.values().map(|s| s.marks.keys().filter(|key| s.counts_for(key) == Some(&lauf.id)).count()).sum::<usize>();
        assert_eq!(lauf.houses as usize, counted, "{} says what the marks say, wherever they are now", lauf.id);
        assert!(lauf.zurueck.is_none() || lauf.houses == 0 && lauf.ended_at.is_some(), "{} is taken back and counts nothing", lauf.id);
        let uhr = lauf.changes();
        assert!(uhr.windows(2).all(|w| w[0].at < w[1].at), "{uhr:?}");
        assert!((uhr[0].at, uhr[uhr.len() - 1].persons) == (lauf.started_at, lauf.persons) && uhr[uhr.len() - 1].at <= lauf.ended_at.unwrap_or(b.now));
        assert!(lauf.ended_at.is_some() == (lauf.status == LaufStatus::Ended));
        let runs = || b.world.gebiete[&lauf.blatt.gebiet].value.aufgabe(&lauf.blatt).is_some_and(|a| b.world.rahmen.runs(a));
        assert!(lauf.ended_at.is_some() || runs(), "nothing runs in a task at rest");
        assert!(lauf.ended_at.is_some() || live(&lauf.blatt.gebiet).is_some(), "what runs, runs in a live Gebiet");
        assert!(lauf.ended_at.is_some() || !b.world.fertig.contains_key(&lauf.blatt), "nothing runs in what is done");
        let sammelt = b.world.gebiete[&lauf.blatt.gebiet].value.aufgabe(&lauf.blatt) == Some(Aufgabe::Einsammeln);
        let there = lauf.mit.iter().filter(|m| m.bis.is_none() || m.blieb);
        assert!(!sammelt || lauf.uhr.len() > 90 || u32::from(lauf.persons) == there.map(|m| u32::from(m.personen)).sum(), "{lauf:?}");
        assert!(lauf.mit.is_empty() != sammelt, "who is at it is known of those who collect");
        assert!(!sammelt || lauf.ended_at.is_some() == (lauf.dabei().count() == 0), "it runs as long as somebody is at it");
        assert!(lauf.mit.iter().all(|m| m.bis.is_none_or(|bis| m.seit <= bis && lauf.ended_at.is_none_or(|end| bis <= end))), "{lauf:?}");
    }
    for sheet in b.sheets.values() {
        assert!(sheet.marks.iter().all(|(key, m)| key.is_wire_valid() && (!m.removed || m.status == Status::Open)));
    }
    assert!(b.log.iter().all(|(by, _)| by != "fremd" && by != "vera"), "who may not write caused nothing");
}

fn run(seed: u64, steps: usize) -> (usize, BTreeSet<&'static str>) {
    let mut rng = Rng(seed);
    let mut b = Bench::furnished();
    let people = crowd();
    let mut accepted = 0;
    for _ in 0..steps {
        b.now += rng.below(2_000) as u64;
        let who = rng.pick(&people).clone();
        let counts = |g: &str, keys: Option<&[Key]>| held_in(|blatt| b.sheets.get(blatt).cloned(), g, keys);
        let body = random_body(&mut rng, &b.world, b.now, &who, &counts);
        let before = (b.world.clone(), b.sheets.clone(), b.log.len());
        let handled = b.run(&who, body.clone());
        match handled.verdict {
            Verdict::Accepted { .. } => accepted += 1,
            Verdict::Rejected { .. } => {
                let written = |sheets: &BTreeMap<BlattId, Sheet>| {
                    sheets.iter().filter(|(_, s)| **s != Sheet::default()).map(|(g, s)| (g.clone(), s.clone())).collect::<Vec<_>>()
                };
                assert!(
                    handled.events.is_empty() && b.world == before.0 && written(&b.sheets) == written(&before.1) && b.log.len() == before.2,
                    "refused, yet changed: {body:?}"
                );
            }
        }
        check(&b);
    }
    // the log is the state
    let mut world = World::default();
    let mut sheets: BTreeMap<BlattId, Sheet> = b.world.gebiete.values().flat_map(|h| h.value.blaetter()).map(|(_, blatt)| (blatt, Sheet::default())).collect();
    for (by, event) in &b.log {
        apply_event(&mut world, &mut sheets, by, event);
    }
    sheets.retain(|_, s| *s != Sheet::default());
    let mut held = b.sheets.clone();
    held.retain(|_, s| *s != Sheet::default());
    assert!(world == b.world && sheets == held, "the events alone give the same state (seed {seed})");
    (accepted, b.log.iter().map(|(_, e)| e.kind()).collect())
}

#[test]
fn whatever_people_send_the_state_makes_sense_and_the_log_is_the_state() {
    let (mut accepted, mut kinds) = (0, BTreeSet::new());
    for seed in [1, 0xBEEF, 0x1234_5678, 42, 7_777_777] {
        let (n, seen) = run(seed, 900);
        accepted += n;
        kinds.extend(seen);
    }
    assert!(accepted > 700, "the run is not all refusals: {accepted} of 4500 accepted");
    let all = [
        "mark-set",
        "marks-removed",
        "note-set",
        "notes-removed",
        "handed-over",
        "rahmen-set",
        "gruppe-set",
        "gruppe-removed",
        "gebiet-set",
        "gebiet-removed",
        "fertig-set",
        "lauf-set",
        "lauf-ended",
        "lauf-gilt",
        "lauf-verworfen",
        "lauf-removed",
    ];
    assert_eq!(kinds, all.into_iter().collect(), "every kind of event happened");
}
