//! Every Gebiet of a task with how far it is and the Läufe that ended there. It needs no sheet: the server says how many houses stand how in every Gebiet
//! the person may read. Of the others they may know the Läufe, but not how far they are; that is said, and never shown as nothing done.
use crate::{ended, houses, Progress};
use fm_domain::{Aufgabe, BlattId, Gebiet, GebietId, Lauf, Tally, World};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Zeile<'w> {
    pub gebiet: &'w Gebiet,
    /// `None`: not known here, because it has no map yet or the person may not read it.
    pub stand: Option<Progress>,
    /// Its ended Läufe, the latest first.
    pub laeufe: Vec<&'w Lauf>,
    /// The sub-areas of a main area.
    pub teile: Vec<Zeile<'w>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feed<'w> {
    /// Of all Gebiete it is known of.
    pub gesamt: Progress,
    /// How many Gebiete are missing in `gesamt`.
    pub unbekannt: usize,
    pub gebiete: Vec<Zeile<'w>>,
}

/// The feed of one task. `tally` says how the houses of a sheet stand, if that is known.
pub fn feed<'w>(world: &'w World, aufgabe: Aufgabe, tally: impl Fn(&BlattId) -> Option<Tally>) -> Feed<'w> {
    let mut latest: Vec<(&Lauf, u64)> = ended(world, aufgabe).collect();
    latest.sort_by_key(|(l, end)| (std::cmp::Reverse(*end), &l.id));
    let mut laeufe: BTreeMap<&BlattId, Vec<&Lauf>> = BTreeMap::new();
    for (lauf, _) in latest {
        laeufe.entry(&lauf.blatt).or_default().push(lauf);
    }
    let mut parts: BTreeMap<&GebietId, Vec<Zeile>> = BTreeMap::new();
    let mut gebiete = Vec::new();
    for gebiet in world.gebiete.values().filter(|held| !held.deleted).map(|held| &held.value) {
        let Some(blatt) = gebiet.blatt(aufgabe) else { continue };
        let stand = tally(&blatt).map(|tally| Progress::of(&tally, houses(gebiet))).filter(|stand| stand.houses > 0);
        let zeile = Zeile { gebiet, stand, laeufe: laeufe.remove(&blatt).unwrap_or_default(), teile: Vec::new() };
        match gebiet.parent.as_ref().filter(|main| world.gebiet(main).is_some()) {
            Some(main) => parts.entry(main).or_default().push(zeile),
            None => gebiete.push(zeile),
        }
    }
    for main in &mut gebiete {
        main.teile = parts.remove(&main.gebiet.id).unwrap_or_default();
        main.stand = with_parts(main);
    }
    let unbekannt = gebiete.iter().filter(|z| z.stand.is_none()).count();
    let gesamt = gebiete.iter().filter_map(|z| z.stand).fold(Progress::default(), |sum, stand| sum + stand);
    Feed { gesamt, unbekannt, gebiete }
}

/// How far a main area is with its sub-areas. They lie inside it and have sheets of their own, so a house can be done in both, and the numbers do not say
/// which: whichever of the two is further counts. That may be too little, never too much.
fn with_parts(main: &Zeile) -> Option<Progress> {
    let own = main.stand?;
    let parts = main.teile.iter().filter_map(|teil| teil.stand).fold(Progress::default(), |sum, stand| sum + stand);
    let further = if parts.settled() > own.settled() { parts } else { own };
    Some(Progress { houses: own.houses.max(parts.houses), ..further })
}
