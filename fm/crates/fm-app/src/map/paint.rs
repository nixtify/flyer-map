//! What of the shown Gebiete stands on the map: the tiles carry the statuses they were made with, and what changed since is told to the
//! map house by house. Only what changed is sent, and only the Gebiete whose sheet moved are looked at.
use super::{bridge, layers};
use crate::core::Ground;
use fm_client::Device;
use fm_domain::{BlattId, Key};
use fm_tiles::{DOTS, HOUSES, STREETS};
use std::{collections::HashMap, rc::Rc};
use wasm_bindgen::JsValue;

/// The layers a house is drawn in, and a street piece.
pub(super) const HOUSE_IN: &[&str] = &[HOUSES, DOTS];
pub(super) const STREET_IN: &[&str] = &[STREETS];

/// A Gebiet to be shown: the sheet its colours come from, and what lies in it.
pub type Shown = (BlattId, Rc<Ground>);

/// A Gebiet on the map, and the status each of its houses and street pieces was last given.
struct Laid {
    blatt: BlattId,
    ground: Rc<Ground>,
    /// The turn of its sheet when it was last looked at.
    turn: u64,
    houses: Vec<u8>,
    streets: Vec<u8>,
}

impl Laid {
    fn new((blatt, ground): Shown, device: &Device) -> Laid {
        let code = |key: &Key| layers::status_code(device.status(&blatt, key));
        let houses: Vec<u8> = ground.field.houses.iter().map(|h| code(&h.key)).collect();
        let streets: Vec<u8> = ground.field.streets.iter().map(|s| code(&s.key)).collect();
        ground.mark(&houses, &streets);
        Laid { turn: device.turn(&blatt), blatt, ground, houses, streets }
    }

    fn is(&self, (blatt, ground): &Shown) -> bool {
        self.blatt == *blatt && Rc::ptr_eq(&self.ground, ground)
    }

    /// Paint what has another status now. Returns how many that were.
    fn follow(&mut self, map: &bridge::MlMap, device: &Device) -> usize {
        let turn = device.turn(&self.blatt);
        if std::mem::replace(&mut self.turn, turn) == turn {
            return 0;
        }
        let (field, place) = (&self.ground.field, self.ground.place);
        // while its marks are being fetched anew it stays as it is, but for what is set on this device meanwhile
        let here = device.holds_sheet(&self.blatt);
        let mut changed = 0;
        let parts = [
            (HOUSE_IN, &mut self.houses, field.houses.iter().map(|h| &h.key).collect::<Vec<_>>()),
            (STREET_IN, &mut self.streets, field.streets.iter().map(|s| &s.key).collect()),
        ];
        for (layers, now, keys) in parts {
            let mut groups: [Vec<f64>; 4] = Default::default();
            for (i, (now, key)) in now.iter_mut().zip(keys).enumerate() {
                if !here && !device.is_pending(&self.blatt, key) {
                    continue;
                }
                let code = layers::status_code(device.status(&self.blatt, key));
                if *now != code {
                    *now = code;
                    groups[usize::from(code)].push(fm_tiles::number(place, i as u32) as f64);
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

pub(super) fn tell(map: &bridge::MlMap, layers: &[&str], ids: &[f64], name: &str, value: &JsValue) {
    if !ids.is_empty() {
        layers.iter().for_each(|layer| bridge::set_state(map, layers::FIELD, layer, ids, name, value));
    }
}

/// The Gebiete on the map.
#[derive(Default)]
pub struct Painted {
    laid: Vec<Laid>,
    /// Shown before: the map still knows what it was told of them, so they come back with what changed since.
    away: Vec<Laid>,
    worked: Worked,
}

/// The one worked in: flags are set on its houses, by the number the map knows each by.
#[derive(Default)]
struct Worked {
    ground: Option<Rc<Ground>>,
    houses: HashMap<Key, f64>,
}

impl Worked {
    fn of(ground: Option<Rc<Ground>>) -> Worked {
        let number = |g: &Ground, i: usize| fm_tiles::number(g.place, i as u32) as f64;
        let houses = ground.iter().flat_map(|g| g.field.houses.iter().enumerate().map(|(i, h)| (h.key.clone(), number(g, i)))).collect();
        Worked { ground, houses }
    }
}

impl Painted {
    /// Have exactly these Gebiete on the map, in the colours of now. Those that stay keep their tiles until the new ones are there. Returns how
    /// many houses and street pieces changed their colour.
    pub fn show(&mut self, map: &bridge::MlMap, mut want: Vec<Shown>, device: &Device) -> usize {
        // (in an order of their own: which one is worked in is no reason to make the tiles anew)
        want.sort_by(|a, b| a.0.cmp(&b.0));
        let same = want.len() == self.laid.len() && want.iter().zip(&self.laid).all(|(w, l)| l.is(w));
        if same {
            return self.laid.iter_mut().map(|l| l.follow(map, device)).sum();
        }
        let mut before: Vec<Laid> = self.laid.drain(..).chain(self.away.drain(..)).collect();
        let mut changed = 0;
        for shown in want {
            let laid = match before.iter().position(|l| l.is(&shown)) {
                Some(at) => {
                    let mut laid = before.swap_remove(at);
                    changed += laid.follow(map, device);
                    laid
                }
                None => Laid::new(shown, device),
            };
            self.laid.push(laid);
        }
        self.away = before;
        if self.laid.is_empty() {
            [HOUSES, DOTS, STREETS].iter().for_each(|layer| bridge::clear_state(map, layers::FIELD, layer));
            self.away.clear();
        }
        Ground::show(self.laid.iter().map(|l| &*l.ground));
        fm_diag::count("map.fed", 1);
        bridge::retile(map, layers::FIELD);
        changed
    }

    pub fn works_in(&self, ground: Option<&Rc<Ground>>) -> bool {
        self.worked.ground.as_ref().map(Rc::as_ptr) == ground.map(Rc::as_ptr)
    }

    /// Flags go to the houses of this Gebiet from now on.
    pub fn work_in(&mut self, ground: Option<Rc<Ground>>) {
        self.worked = Worked::of(ground);
    }
}

/// One flag (`sel`, `hint`, `note`) on a few houses at a time: the house of the open sheet, or those of a Strecke being put together. Only
/// what changed is sent.
#[derive(Default)]
pub struct Marked {
    on: Vec<Key>,
}

impl Marked {
    pub fn set(&mut self, map: &bridge::MlMap, painted: &Painted, name: &str, keys: Vec<Key>) {
        if self.on == keys {
            return;
        }
        let gone: Vec<&Key> = self.on.iter().filter(|k| !keys.contains(k)).collect();
        let new: Vec<&Key> = keys.iter().filter(|k| !self.on.contains(k)).collect();
        for (list, on) in [(gone, false), (new, true)] {
            let ids: Vec<f64> = list.into_iter().filter_map(|k| painted.worked.houses.get(k).copied()).collect();
            tell(map, HOUSE_IN, &ids, name, &JsValue::from_bool(on));
        }
        self.on = keys;
    }

    pub fn forget(&mut self) {
        self.on.clear();
    }
}
