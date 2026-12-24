//! What the ended Läufe took and what came of it: sums, with nothing averaged that is not said together with what it rests on.
use crate::{ended, most_persons};
use fm_domain::{Aufgabe, GebietId, GruppeId, Lauf, LaufTime, World};
use std::collections::BTreeMap;

pub(crate) const HOUR_MS: f64 = 3_600_000.0;

/// Several Läufe together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summe {
    pub laeufe: u32,
    /// In how many of them somebody guessed (a part of) the time afterwards.
    pub geschaetzte: u32,
    pub time: LaufTime,
    /// Houses that stand completed by them.
    pub houses: u32,
    /// The Läufe [`Summe::houses_per_hour`] rests on, with their houses and the time of all their people (ms).
    pub basis: (u32, u32, u64),
}

impl Summe {
    fn add(&mut self, lauf: &Lauf, aufgabe: Aufgabe) {
        // (it has ended: the moment asked for changes nothing)
        let time = lauf.time(lauf.ended_at.unwrap_or(lauf.started_at));
        self.laeufe += 1;
        self.geschaetzte += u32::from(time.geschaetzt > 0);
        self.time.ran += time.ran;
        self.time.persons += time.persons;
        self.time.geschaetzt += time.geschaetzt;
        self.houses += lauf.houses;
        // many collect without marking a single house: that says nothing about how fast they were
        let says_nothing = aufgabe == Aufgabe::Einsammeln && lauf.houses == 0;
        if time.persons > 0 && !says_nothing {
            let (laeufe, houses, persons) = self.basis;
            self.basis = (laeufe + 1, houses + lauf.houses, persons + time.persons);
        }
    }

    /// Houses for every hour of every person (Häuser je Personenstunde), to be shown with the number of Läufe in `basis`; `None` without any.
    pub fn houses_per_hour(&self) -> Option<f64> {
        let (laeufe, houses, persons) = self.basis;
        (laeufe > 0).then(|| f64::from(houses) / (persons as f64 / HOUR_MS))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Auswertung {
    pub gesamt: Summe,
    /// By the Gruppe that had the Gebiet when the Lauf began; `None`: no Gruppe had it.
    pub gruppen: BTreeMap<Option<GruppeId>, Summe>,
    pub gebiete: BTreeMap<GebietId, Summe>,
    /// How many Läufe had so many people out at once at the most.
    pub personen: BTreeMap<u16, u32>,
}

/// What the ended Läufe of a task add up to.
pub fn auswertung(world: &World, aufgabe: Aufgabe) -> Auswertung {
    let mut all = Auswertung::default();
    for lauf in ended(world, aufgabe) {
        let gruppe = all.gruppen.entry(lauf.gruppe.clone()).or_default();
        let gebiet = all.gebiete.entry(lauf.blatt.gebiet.clone()).or_default();
        for summe in [&mut all.gesamt, gruppe, gebiet] {
            summe.add(lauf, aufgabe);
        }
        *all.personen.entry(most_persons(lauf)).or_default() += 1;
    }
    all
}
