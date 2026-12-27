//! What the Gebiet worked in still lacks on this device: a map without houses, or houses whose marks nobody here knows, says nothing by itself.
use super::Core;
use fm_domain::{Action, BlattId, GebietId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// Its houses and streets, though it has a map.
    Houses,
    /// What is done in it: its houses would all look open.
    Marks,
}

impl Core {
    /// `None` also where there is nothing to wait for: it has no map yet, its pieces cannot be used, or its marks are not for this person.
    pub fn missing(self, gebiet: &GebietId) -> Option<Missing> {
        self.read(|i| {
            let pins = &i.device.world().gebiet(gebiet)?.map.as_ref()?.pins;
            let made_of = |names: &Vec<String>| names.iter().eq(pins.iter().map(|p| &p.name));
            if i.unusable.get(gebiet).is_some_and(made_of) {
                return None;
            }
            if !i.grounds.get(gebiet).is_some_and(|(names, _)| made_of(names)) {
                return Some(Missing::Houses);
            }
            let here = i.device.holds_sheet(&BlattId::own(gebiet)) || !i.device.may(Action::Read, gebiet, super::now());
            (!here).then_some(Missing::Marks)
        })
        .flatten()
    }
}
