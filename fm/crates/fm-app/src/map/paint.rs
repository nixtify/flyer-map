//! What of the opened Gebiet stands on the map: its tiles carry the statuses they were made with, and what changed since is told to the
//! map house by house. Only what changed is sent.
use super::{bridge, layers};
use crate::core::Ground;
use fm_domain::{Key, Status};
use fm_tiles::{DOTS, HOUSES, STREETS};
use std::{collections::HashMap, rc::Rc};
use wasm_bindgen::JsValue;

/// The layers a house is drawn in, and a street piece.
const HOUSE_IN: &[&str] = &[HOUSES, DOTS];
const STREET_IN: &[&str] = &[STREETS];

/// The Gebiet on the map, and the status each of its houses and street pieces was last given.
pub struct Painted {
    ground: Rc<Ground>,
    houses: Vec<u8>,
    streets: Vec<u8>,
    /// The number the map knows each key by.
    numbers: HashMap<Key, (&'static [&'static str], f64)>,
}

fn tell(map: &bridge::MlMap, layers: &[&str], ids: &[f64], name: &str, value: &JsValue) {
    if !ids.is_empty() {
        layers.iter().for_each(|layer| bridge::set_state(map, layers::FIELD, layer, ids, name, value));
    }
}

impl Painted {
    /// Put a Gebiet on the map, in the stead of the one before.
    pub fn new(map: &bridge::MlMap, ground: Rc<Ground>, status: impl Fn(&Key) -> Status) -> Painted {
        let code = |key: &Key| layers::status_code(status(key));
        let houses: Vec<u8> = ground.field.houses.iter().map(|h| code(&h.key)).collect();
        let streets: Vec<u8> = ground.field.streets.iter().map(|s| code(&s.key)).collect();
        ground.show(&houses, &streets);
        draw_anew(map);
        let number = |i: usize| fm_tiles::number(ground.place, i as u32) as f64;
        let numbers = (ground.field.houses.iter().enumerate().map(|(i, h)| (h.key.clone(), (HOUSE_IN, number(i)))))
            .chain(ground.field.streets.iter().enumerate().map(|(i, s)| (s.key.clone(), (STREET_IN, number(i)))))
            .collect();
        Painted { ground, houses, streets, numbers }
    }

    /// Take the Gebiet off the map.
    pub fn clear(map: &bridge::MlMap) {
        Ground::show_none();
        draw_anew(map);
    }

    pub fn is_of(&self, ground: &Rc<Ground>) -> bool {
        Rc::ptr_eq(&self.ground, ground)
    }

    /// Paint what has another status now. Returns how many that were.
    pub fn follow(&mut self, map: &bridge::MlMap, status: impl Fn(&Key) -> Status) -> usize {
        let field = &self.ground.field;
        let mut changed = 0;
        let parts = [
            (HOUSE_IN, &mut self.houses, field.houses.iter().map(|h| &h.key).collect::<Vec<_>>()),
            (STREET_IN, &mut self.streets, field.streets.iter().map(|s| &s.key).collect()),
        ];
        for (layers, now, keys) in parts {
            let mut groups: [Vec<f64>; 4] = Default::default();
            for (i, (now, key)) in now.iter_mut().zip(keys).enumerate() {
                let code = layers::status_code(status(key));
                if *now != code {
                    *now = code;
                    groups[usize::from(code)].push(fm_tiles::number(self.ground.place, i as u32) as f64);
                }
            }
            for (code, ids) in groups.iter().enumerate() {
                changed += ids.len();
                tell(map, layers, ids, "s", &JsValue::from(code as u32));
            }
        }
        if changed > 0 {
            self.ground.mark(&self.houses, &self.streets);
        }
        changed
    }
}

/// Nothing told so far holds for the tiles that come now.
fn draw_anew(map: &bridge::MlMap) {
    fm_diag::count("map.fed", 1);
    [HOUSES, DOTS, STREETS].iter().for_each(|layer| bridge::clear_state(map, layers::FIELD, layer));
    bridge::retile(map, layers::FIELD);
}

/// One flag (`sel`, `hint`, `note`) on a few houses at a time: the house of the open sheet, or those of a Strecke being put together. Only
/// what changed is sent.
#[derive(Default)]
pub struct Marked {
    on: Vec<Key>,
}

impl Marked {
    pub fn set(&mut self, map: &bridge::MlMap, painted: Option<&Painted>, name: &str, keys: Vec<Key>) {
        let Some(painted) = painted.filter(|_| self.on != keys) else { return };
        let gone: Vec<&Key> = self.on.iter().filter(|k| !keys.contains(k)).collect();
        let new: Vec<&Key> = keys.iter().filter(|k| !self.on.contains(k)).collect();
        for (list, on) in [(gone, false), (new, true)] {
            let ids: Vec<f64> = list.into_iter().filter_map(|k| painted.numbers.get(k)).filter(|(layers, _)| *layers == HOUSE_IN).map(|(_, n)| *n).collect();
            tell(map, HOUSE_IN, &ids, name, &JsValue::from_bool(on));
        }
        self.on = keys;
    }

    pub fn forget(&mut self) {
        self.on.clear();
    }
}
