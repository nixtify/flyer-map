//! One Gebiet in the colours of its Läufe, while its timeline asks for it: over the statuses of its houses and street pieces the map is told a colour
//! of the timeline ([`crate::model::lauffarben`]), and `null` when it goes back to them.
use super::{
    layers,
    paint::{tell, HOUSE_IN, STREET_IN},
    view::with,
};
use crate::{
    app::state::Ui,
    core::Core,
    model::lauffarben::{self, Gefaerbt},
};
use fm_bilanz::Reihe;
use fm_domain::{BlattId, LaufId};
use leptos::prelude::*;
use std::collections::BTreeMap;
use wasm_bindgen::JsValue;

/// What the map was told, by the number it knows each house and each street piece by.
#[derive(Clone, Debug, Default, PartialEq)]
struct Codes {
    houses: BTreeMap<u64, u8>,
    streets: BTreeMap<u64, u8>,
}

/// What has to be told so that `now` stands where `before` stood: the numbers for each code, `None` for those that are free again.
fn changes(before: &BTreeMap<u64, u8>, now: &BTreeMap<u64, u8>) -> BTreeMap<Option<u8>, Vec<f64>> {
    let mut all: BTreeMap<Option<u8>, Vec<f64>> = BTreeMap::new();
    let gone = before.keys().filter(|id| !now.contains_key(id)).map(|id| (*id, None));
    let new = now.iter().filter(|(id, code)| before.get(id) != Some(code)).map(|(id, code)| (*id, Some(*code)));
    gone.chain(new).for_each(|(id, code)| all.entry(code).or_default().push(id as f64));
    all
}

/// What the colours of a sheet hang on, apart from what is asked for: whether its marks are here and when they changed, its Läufe, whether it was said
/// to be done as a whole, and the place of its houses.
type State = (bool, u64, Vec<LaufId>, bool, Option<u32>);

fn state(core: Core, blatt: &BlattId) -> Option<State> {
    core.rev.track();
    let place = core.ground(&blatt.gebiet).map(|g| g.place);
    core.peek(|i| {
        let world = i.device.world();
        let laeufe = world.laeufe.values().filter(|l| l.blatt == *blatt).map(|l| l.id.clone()).collect();
        (i.device.holds_sheet(blatt), i.device.turn(blatt), laeufe, world.fertig.contains_key(blatt), place)
    })
}

fn codes(core: Core, wanted: Option<Gefaerbt>) -> Codes {
    let Some(wanted) = wanted else { return Codes::default() };
    let Some(ground) = core.ground(&wanted.blatt.gebiet) else { return Codes::default() };
    let of = |i: &crate::core::Inner| {
        let sheet = i.device.sheet(&wanted.blatt)?;
        let reihe = Reihe::of(i.device.world(), &wanted.blatt);
        let code = |key| layers::lauf_code(lauffarben::farbe_of(&reihe, &sheet, key, wanted.nur.as_ref()));
        let number = |i: usize| fm_tiles::number(ground.place, i as u32);
        Some(Codes {
            houses: ground.field.houses.iter().enumerate().map(|(i, h)| (number(i), code(&h.key))).collect(),
            streets: ground.field.streets.iter().enumerate().map(|(i, s)| (number(i), code(&s.key))).collect(),
        })
    };
    core.peek(of).flatten().unwrap_or_default()
}

/// Keep the colours on the map as the timeline and the marks say.
pub fn follow(core: Core, ui: Ui, epoch: RwSignal<u32>) {
    // (somebody marks somewhere all the time: the sheet is gone through only when something of it changed)
    let state = Memo::new(move |_| ui.laeufe.get().and_then(|l| state(core, &l.blatt)));
    let codes = Memo::new(move |_| {
        // (read, not only tracked: a memo nobody reads never looks at what it hangs on)
        let _ = state.get();
        codes(core, ui.laeufe.get())
    });
    Effect::new(move |told: Option<(u32, Codes)>| {
        let (style, now) = (epoch.get(), codes.get());
        // (a new style knows nothing of what was told before)
        let before = told.filter(|(then, _)| *then == style).map(|(_, codes)| codes).unwrap_or_default();
        let done = with(|h| {
            for (layers, before, now) in [(HOUSE_IN, &before.houses, &now.houses), (STREET_IN, &before.streets, &now.streets)] {
                for (code, ids) in changes(before, now) {
                    tell(&h.map, layers, &ids, "l", &code.map_or(JsValue::NULL, JsValue::from));
                }
            }
        });
        (style, if done.is_some() { now } else { before })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_told_and_what_is_free_again() {
        let codes = |all: &[(u64, u8)]| all.iter().copied().collect::<BTreeMap<_, _>>();
        let (before, now) = (codes(&[(1, 10), (2, 11), (3, 12)]), codes(&[(2, 11), (3, 13), (4, 13)]));
        assert_eq!(changes(&before, &now), BTreeMap::from([(None, vec![1.0]), (Some(13), vec![3.0, 4.0])]));
        assert!(changes(&now, &now).is_empty());
    }
}
