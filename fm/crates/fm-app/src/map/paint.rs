//! Keeping the map's colours in step with the device: what is painted is remembered, and only what changed is sent to MapLibre.
use super::{bridge, layers};
use fm_domain::{Key, Status};
use std::collections::HashMap;
use wasm_bindgen::JsValue;

#[derive(Default)]
pub struct Painted {
    now: HashMap<Key, u8>,
}

impl Painted {
    pub fn forget(&mut self) {
        self.now.clear();
    }

    /// Paint `wanted` (every key of the opened Gebiet with its status). Returns how many keys changed colour.
    pub fn paint(&mut self, map: &bridge::MlMap, wanted: impl Iterator<Item = (Key, Status)>) -> usize {
        let mut groups: [Vec<String>; 4] = Default::default();
        for (key, status) in wanted {
            let code = layers::status_code(status);
            if self.now.get(&key) != Some(&code) {
                groups[usize::from(code)].push(key.as_str().to_string());
                self.now.insert(key, code);
            }
        }
        let mut n = 0;
        for (code, keys) in groups.iter().enumerate() {
            if keys.is_empty() {
                continue;
            }
            n += keys.len();
            let joined = keys.join("\n");
            for source in layers::PAINTED {
                bridge::set_state(map, source, &joined, "s", &JsValue::from(code as u32));
            }
        }
        n
    }
}

/// One feature-state flag (`sel`, `hint`, `note`) on a few houses at a time: the house of the open sheet, or those of a Strecke being put
/// together. Only what changed is sent.
#[derive(Default)]
pub struct Marked {
    on: Vec<Key>,
}

impl Marked {
    /// Did it change anything?
    pub fn set(&mut self, map: &bridge::MlMap, name: &str, keys: Vec<Key>) -> bool {
        if self.on == keys {
            return false;
        }
        let gone: Vec<&str> = self.on.iter().filter(|k| !keys.contains(k)).map(Key::as_str).collect();
        let new: Vec<&str> = keys.iter().filter(|k| !self.on.contains(k)).map(Key::as_str).collect();
        for (list, on) in [(gone, false), (new, true)] {
            if list.is_empty() {
                continue;
            }
            let joined = list.join("\n");
            for source in [layers::HOUSES, layers::DOTS] {
                bridge::set_state(map, source, &joined, name, &JsValue::from_bool(on));
            }
        }
        self.on = keys;
        true
    }

    pub fn forget(&mut self) {
        self.on.clear();
    }
}
