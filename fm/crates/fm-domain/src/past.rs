//! What was stored before collecting had a Lauf: then a Gebiet just named who had taken it over. It is read as the Lauf it would be today, so that whoever
//! held a Gebiet when the app was updated goes on in it and loses no house.
use crate::{
    ids::LaufId,
    mit::Mitwirkend,
    model::{Join, Lauf, LaufStatus},
    uhr::Change,
    world::World,
};
use fm_rights::Aufgabe;
use serde::{Deserialize, Serialize};

/// Who had taken a Gebiet over, and when (server time, ms). Read, and never written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uebernahme {
    pub by: String,
    pub at: u64,
}

impl World {
    /// Give everybody who holds a Gebiet as it was before the Lauf they hold it with now. Whether there was one to give. The same world gives the
    /// same Läufe, on the server and on every device. (Also where the task rests: a Gebiet could be taken over there, and somebody gives it back.)
    pub fn bring_up_to_date(&mut self) -> bool {
        let held: Vec<_> = self
            .gebiete
            .values_mut()
            .filter_map(|h| Some((h.value.uebernommen.take()?, h)))
            .filter(|(_, h)| !h.deleted)
            .filter_map(|(old, h)| Some((old, h.value.blatt(Aufgabe::Einsammeln)?, h.value.einsammeln.clone())))
            .collect();
        for (old, blatt, gruppe) in &held {
            let under_way = self.laeufe.values_mut().find(|l| l.status == LaufStatus::Active && l.blatt == *blatt);
            if let Some(lauf) = under_way {
                // (one that somebody of the Gruppe runs there: they are at it, with all it counts)
                if lauf.mit.is_empty() {
                    lauf.mit.push(Mitwirkend::new(&old.by, lauf.persons, old.at.max(lauf.started_at)));
                    lauf.regung = None;
                }
                continue;
            }
            let id = LaufId::new(format!("{}-{:x}", blatt.gebiet, old.at));
            let lauf = Lauf {
                id: id.clone(),
                name: None,
                blatt: blatt.clone(),
                gruppe: gruppe.clone(),
                persons: 1,
                join: Join::Team,
                status: LaufStatus::Active,
                started_at: old.at,
                ended_at: None,
                // nobody took the time then, and none is made up: it pauses until somebody goes on
                uhr: vec![Change { at: old.at, persons: 1, paused: true }],
                regung: None,
                geschaetzt: 0,
                houses: 0,
                mit: vec![Mitwirkend::new(&old.by, 1, old.at)],
                zurueck: None,
                auch: Default::default(),
                by: old.by.clone(),
                rev: 1,
            };
            self.laeufe.entry(id).or_insert(lauf);
        }
        !held.is_empty()
    }
}
