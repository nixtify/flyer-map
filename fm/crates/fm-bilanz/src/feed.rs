//! Every Gebiet of a task with how far it is, who is out in it and the Läufe that ended there. It needs no sheet: the server says how many houses stand how
//! in every Gebiet the person knows. Where it did not say (no map yet), that is said, and never shown as nothing done.
use crate::{ended, houses, stand, zurueckgenommen, Groesse, Progress};
use fm_domain::{Aufgabe, BlattId, Fertig, Gebiet, GebietId, Lauf, LaufStatus, Tally, World};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Zeile<'w> {
    pub gebiet: &'w Gebiet,
    /// `None`: not known here, because it has no map yet or the server did not say.
    pub stand: Option<Progress>,
    /// It may be further than `stand` says ([`with_parts`]).
    pub mindestens: bool,
    /// Somebody said of the whole that it is done: `stand` rests on that word, not on marks.
    pub gemeldet: Option<&'w Fertig>,
    /// Its ended Läufe, the latest first.
    pub laeufe: Vec<&'w Lauf>,
    /// How many Läufe ended in it and were taken back.
    pub zurueck: usize,
    /// How many are out in it now; `None`: no Lauf is under way that the person may know of.
    pub unterwegs: Option<u16>,
    /// The sub-areas of a main area.
    pub teile: Vec<Zeile<'w>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feed<'w> {
    /// Of all Gebiete it is known of.
    pub gesamt: Progress,
    /// The ground of all of them. (A sub-area lies inside its main area and adds nothing.)
    pub groesse: Groesse,
    /// How many Gebiete are missing in `gesamt`.
    pub unbekannt: usize,
    pub gebiete: Vec<Zeile<'w>>,
}

impl<'w> Feed<'w> {
    /// Every ended Lauf that counts, with the Gebiet it was in, the latest first. (What is gone from the Aktion with its Gebiet is not in the feed.)
    pub fn laeufe(&self) -> Vec<(&'w Gebiet, &'w Lauf)> {
        let mut all: Vec<_> = self.zeilen().flat_map(|z| z.laeufe.iter().map(|lauf| (z.gebiet, *lauf))).collect();
        all.sort_by_key(|(_, lauf)| (std::cmp::Reverse(lauf.ended_at), &lauf.id));
        all
    }

    /// How many Läufe were taken back in all these Gebiete.
    pub fn zurueck(&self) -> usize {
        self.zeilen().map(|z| z.zurueck).sum()
    }

    /// Every Gebiet, each main area before its sub-areas.
    fn zeilen(&self) -> impl Iterator<Item = &Zeile<'w>> {
        self.gebiete.iter().flat_map(|main| std::iter::once(main).chain(&main.teile))
    }
}

/// The feed of one task. `tally` says how the houses of a sheet stand, if that is known.
pub fn feed<'w>(world: &'w World, aufgabe: Aufgabe, tally: impl Fn(&BlattId) -> Option<Tally>) -> Feed<'w> {
    let mut latest: Vec<(&Lauf, u64)> = ended(world, aufgabe).collect();
    latest.sort_by_key(|(l, end)| (std::cmp::Reverse(*end), &l.id));
    let mut laeufe: BTreeMap<&BlattId, Vec<&Lauf>> = BTreeMap::new();
    for (lauf, _) in latest {
        laeufe.entry(&lauf.blatt).or_default().push(lauf);
    }
    let mut zurueck: BTreeMap<&BlattId, usize> = BTreeMap::new();
    zurueckgenommen(world, aufgabe).for_each(|lauf| *zurueck.entry(&lauf.blatt).or_default() += 1);
    let mut unterwegs: BTreeMap<&BlattId, u16> = BTreeMap::new();
    for lauf in world.laeufe.values().filter(|l| l.status == LaufStatus::Active) {
        let out = unterwegs.entry(&lauf.blatt).or_default();
        *out = out.saturating_add(lauf.persons);
    }
    let mut parts: BTreeMap<&GebietId, Vec<Zeile>> = BTreeMap::new();
    let mut gebiete = Vec::new();
    for gebiet in world.gebiete.values().filter(|held| !held.deleted).map(|held| &held.value) {
        let Some(blatt) = gebiet.blatt(aufgabe) else { continue };
        let stand = tally(&blatt).map(|tally| stand(world, &blatt, &tally, houses(gebiet))).filter(|stand| stand.houses > 0);
        let gemeldet = world.fertig.get(&blatt);
        let laeufe = laeufe.remove(&blatt).unwrap_or_default();
        let zurueck = zurueck.get(&blatt).copied().unwrap_or(0);
        let zeile = Zeile { gebiet, stand, mindestens: false, gemeldet, laeufe, zurueck, unterwegs: unterwegs.get(&blatt).copied(), teile: Vec::new() };
        match gebiet.parent.as_ref().filter(|main| world.gebiet(main).is_some()) {
            Some(main) => parts.entry(main).or_default().push(zeile),
            None => gebiete.push(zeile),
        }
    }
    for main in &mut gebiete {
        main.teile = parts.remove(&main.gebiet.id).unwrap_or_default();
        (main.stand, main.mindestens) = with_parts(main);
    }
    let unbekannt = gebiete.iter().filter(|z| z.stand.is_none()).count();
    let gesamt = gebiete.iter().filter_map(|z| z.stand).fold(Progress::default(), |sum, stand| sum + stand);
    let groesse = Groesse::sum(gebiete.iter().map(|z| Groesse::of(z.gebiet)));
    Feed { gesamt, groesse, unbekannt, gebiete }
}

/// How far a main area is with its sub-areas. They lie inside it and have sheets of their own, so a house can be done in both, and the numbers do not say
/// which: whichever of the two is further counts. That may be too little, never too much; whether it may be is the second answer.
fn with_parts(main: &Zeile) -> (Option<Progress>, bool) {
    let Some(own) = main.stand else { return (None, false) };
    let parts = main.teile.iter().filter_map(|teil| teil.stand).fold(Progress::default(), |sum, stand| sum + stand);
    let further = if parts.settled() > own.settled() { parts } else { own };
    let stand = Progress { houses: own.houses.max(parts.houses), ..further };
    (Some(stand), own.settled() > 0 && parts.settled() > 0 && stand.open() > 0)
}
