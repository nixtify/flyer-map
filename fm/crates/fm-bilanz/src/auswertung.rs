//! What the ended Läufe took and what came of it: sums, with nothing averaged that is not said together with what it rests on.
use crate::{ended, most_persons, vergessen};
use fm_domain::{Aufgabe, GebietId, GruppeId, Lauf, LaufTime, World};
use std::collections::BTreeMap;

pub(crate) const HOUR_MS: f64 = 3_600_000.0;

/// Several Läufe together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summe {
    pub laeufe: u32,
    /// In how many of them somebody guessed (a part of) the time afterwards.
    pub geschaetzte: u32,
    /// How many of them were most likely forgotten ([`vergessen`]): their time is not in `time` and they are not in `basis`.
    pub vergessene: u32,
    pub time: LaufTime,
    /// Houses that stand completed by them.
    pub houses: u32,
    pub basis: Basis,
}

/// The Läufe [`Summe::houses_per_hour`] rests on: those that say something about the pace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Basis {
    pub laeufe: u32,
    /// How many of these have a time that was (partly) guessed.
    pub geschaetzte: u32,
    pub houses: u32,
    /// The time of all their people (ms).
    pub persons: u64,
}

impl Summe {
    fn add(&mut self, lauf: &Lauf, time: LaufTime, aufgabe: Aufgabe) {
        self.laeufe += 1;
        self.houses += lauf.houses;
        if vergessen(lauf) {
            self.vergessene += 1;
            return;
        }
        let geschaetzt = u32::from(time.geschaetzt > 0);
        self.geschaetzte += geschaetzt;
        self.time.ran += time.ran;
        self.time.persons += time.persons;
        self.time.geschaetzt += time.geschaetzt;
        // many collect without marking a single house: that says nothing about how fast they were
        let says_nothing = aufgabe == Aufgabe::Einsammeln && lauf.houses == 0;
        if time.persons > 0 && !says_nothing {
            self.basis.laeufe += 1;
            self.basis.geschaetzte += geschaetzt;
            self.basis.houses += lauf.houses;
            self.basis.persons += time.persons;
        }
    }

    /// Houses for every hour of every person (Häuser je Personenstunde), to be shown with what is in `basis`; `None` before that is an hour: ten houses in
    /// five minutes are not 120 in an hour.
    pub fn houses_per_hour(&self) -> Option<f64> {
        (self.basis.persons >= HOUR_MS as u64).then(|| f64::from(self.basis.houses) / (self.basis.persons as f64 / HOUR_MS))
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
    for (lauf, end) in ended(world, aufgabe) {
        let gruppe = all.gruppen.entry(lauf.gruppe.clone()).or_default();
        let gebiet = all.gebiete.entry(lauf.blatt.gebiet.clone()).or_default();
        for summe in [&mut all.gesamt, gruppe, gebiet] {
            summe.add(lauf, lauf.time(end), aufgabe);
        }
        *all.personen.entry(most_persons(lauf, end)).or_default() += 1;
    }
    all
}
