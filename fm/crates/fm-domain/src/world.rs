//! The small part of an Aktion: Gruppen, Gebiete, Läufe. A few hundred things, held whole on the server and on every device that may see them.
use crate::{
    blatt::BlattId,
    event::Event,
    fertig::Fertig,
    ids::LaufId,
    model::{Gebiet, Gruppe, Lauf},
    past::Uebernahme,
    rahmen::Rahmen,
};
use fm_rights::{Aufgabe, GebietId, GruppeId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

fn is_false(flag: &bool) -> bool {
    !*flag
}

/// A thing and whether it is deleted. A deleted thing stays (its id is never used again, and its revision still counts) and stays deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held<T> {
    pub value: T,
    #[serde(default, skip_serializing_if = "is_false")]
    pub deleted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct World {
    #[serde(default)]
    pub rahmen: Rahmen,
    pub gruppen: BTreeMap<GruppeId, Held<Gruppe>>,
    pub gebiete: BTreeMap<GebietId, Held<Gebiet>>,
    pub laeufe: BTreeMap<LaufId, Lauf>,
    /// The ids of deleted Läufe: none is used again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub laeufe_weg: BTreeSet<LaufId>,
    /// What somebody said is done as a whole, per task.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fertig: BTreeMap<BlattId, Fertig>,
}

/// Take `new` unless what is held is of a later revision. Deleted stays deleted.
fn put<K: Ord, T>(map: &mut BTreeMap<K, Held<T>>, id: K, new: T, rev: impl Fn(&T) -> u64) {
    match map.get_mut(&id) {
        Some(held) if rev(&held.value) <= rev(&new) => held.value = new,
        Some(_) => {}
        None => {
            map.insert(id, Held { value: new, deleted: false });
        }
    }
}

impl World {
    /// What a world event means. `false`: the event is not about the world (it is about marks or notes).
    pub fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::RahmenSet { rahmen } => {
                if self.rahmen.rev <= rahmen.rev {
                    self.rahmen = rahmen.clone();
                }
            }
            Event::GruppeSet { gruppe } => put(&mut self.gruppen, gruppe.id.clone(), gruppe.clone(), |g| g.rev),
            Event::GruppeRemoved { id, rev } => {
                if let Some(held) = self.gruppen.get_mut(id).filter(|h| h.value.rev <= *rev) {
                    held.value.rev = *rev;
                    held.deleted = true;
                }
            }
            Event::GebietSet { gebiet, .. } => put(&mut self.gebiete, gebiet.id.clone(), gebiet.clone(), |g| g.rev),
            Event::GebietRemoved { id, rev } => {
                if let Some(held) = self.gebiete.get_mut(id).filter(|h| h.value.rev <= *rev) {
                    held.value.rev = *rev;
                    held.deleted = true;
                    self.fertig.retain(|blatt, _| blatt.gebiet != *id);
                }
            }
            // (it carries no revision: it means what it says in the order of the log)
            Event::FertigSet { blatt, fertig: Some(fertig) } => {
                self.fertig.insert(blatt.clone(), fertig.clone());
            }
            Event::FertigSet { blatt, fertig: None } => {
                self.fertig.remove(blatt);
            }
            Event::Collected { gebiet, by, at } => {
                if let Some(held) = self.gebiete.get_mut(gebiet) {
                    held.value.uebernommen = Some(Uebernahme { by: by.clone(), at: *at });
                }
            }
            Event::Released { gebiet } => {
                if let Some(held) = self.gebiete.get_mut(gebiet) {
                    held.value.uebernommen = None;
                }
            }
            Event::LaufSet { lauf, .. } | Event::LaufEnded { lauf } => {
                if !self.laeufe_weg.contains(&lauf.id) && self.laeufe.get(&lauf.id).is_none_or(|old| old.rev <= lauf.rev) {
                    self.laeufe.insert(lauf.id.clone(), lauf.clone());
                }
            }
            Event::LaufRemoved { lauf } => {
                self.laeufe.remove(&lauf.id);
                self.laeufe_weg.insert(lauf.id.clone());
            }
            Event::MarkSet { .. }
            | Event::MarksRemoved { .. }
            | Event::NoteSet { .. }
            | Event::NotesRemoved { .. }
            | Event::HandedOver { .. }
            | Event::LaufGilt { .. }
            | Event::LaufVerworfen { .. } => return false,
        }
        true
    }

    /// The task of a sheet, also when its Gebiet has been deleted since: what was worked there was.
    pub fn aufgabe(&self, blatt: &BlattId) -> Option<Aufgabe> {
        self.gebiete.get(&blatt.gebiet)?.value.aufgabe(blatt)
    }

    /// The Gebiet, if it is there and not deleted.
    pub fn gebiet(&self, id: &GebietId) -> Option<&Gebiet> {
        self.gebiete.get(id).filter(|h| !h.deleted).map(|h| &h.value)
    }

    /// The Gruppe, if it is there and not deleted.
    pub fn gruppe(&self, id: &GruppeId) -> Option<&Gruppe> {
        self.gruppen.get(id).filter(|h| !h.deleted).map(|h| &h.value)
    }
}
