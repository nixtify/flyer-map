//! Every Gebiet of a task with how far it is and the Läufe that ended there. It needs no sheet: the server says of every Gebiet how many houses stand how.
use crate::{ended, houses, Progress};
use fm_domain::{Aufgabe, BlattId, Gebiet, GebietId, Lauf, Tally, World};

#[derive(Clone, Debug, PartialEq)]
pub struct Zeile<'w> {
    pub gebiet: &'w Gebiet,
    /// Of a main area: with its sub-areas.
    pub stand: Progress,
    /// Its ended Läufe, the latest first.
    pub laeufe: Vec<&'w Lauf>,
    /// The sub-areas of a main area.
    pub teile: Vec<Zeile<'w>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feed<'w> {
    /// Of all Gebiete whose houses are known.
    pub gesamt: Progress,
    /// Gebiete without a map yet: how many houses they have nobody knows, so they are missing in `gesamt`.
    pub ohne_karte: usize,
    pub gebiete: Vec<Zeile<'w>>,
}

/// The feed of one task. `tally` says how the houses of a sheet stand.
pub fn feed<'w>(world: &'w World, aufgabe: Aufgabe, tally: impl Fn(&BlattId) -> Tally) -> Feed<'w> {
    let mut laeufe: Vec<&Lauf> = ended(world, aufgabe).collect();
    laeufe.sort_by_key(|l| (std::cmp::Reverse(l.ended_at), &l.id));
    let zeile = |gebiet: &'w Gebiet| {
        let blatt = gebiet.blatt(aufgabe)?;
        let stand = Progress::of(&tally(&blatt), houses(gebiet));
        let laeufe = laeufe.iter().copied().filter(|l| l.blatt == blatt).collect();
        Some(Zeile { gebiet, stand, laeufe, teile: Vec::new() })
    };
    let there = || world.gebiete.values().filter(|held| !held.deleted).map(|held| &held.value);
    let parts = |main: &GebietId| there().filter(|g| g.parent.as_ref() == Some(main)).filter_map(zeile).collect::<Vec<_>>();
    let top = there().filter(|g| g.parent.as_ref().is_none_or(|main| world.gebiet(main).is_none()));
    let gebiete: Vec<Zeile> = top.filter_map(|g| Some(with_parts(zeile(g)?, parts(&g.id)))).collect();
    let (known, unknown): (Vec<_>, Vec<_>) = gebiete.iter().map(|z| z.stand).partition(|stand| stand.houses > 0);
    Feed { gesamt: known.into_iter().fold(Progress::default(), |sum, stand| sum + stand), ohne_karte: unknown.len(), gebiete }
}

/// A main area with what was done in its sub-areas. They lie inside it, so its own houses already include theirs.
fn with_parts<'w>(main: Zeile<'w>, teile: Vec<Zeile<'w>>) -> Zeile<'w> {
    let sum = teile.iter().fold(Progress::default(), |sum, teil| sum + teil.stand);
    let stand = Progress { houses: main.stand.houses.max(sum.houses), ..main.stand + sum };
    Zeile { stand, teile, ..main }
}
