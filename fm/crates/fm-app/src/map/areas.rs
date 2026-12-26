//! The Gebiete on the map: the greener the further they are, with the colour of the Gruppe as their edge and a sign that says how far
//! ([`super::signs`]). In the Gebiet worked in the houses say it themselves, so there the green and the sign make way for them; the same where
//! the houses of others are shown ([`super::city`]).
//!
//! The outlines go to the map when one of them changed. How far a Gebiet is, and which is worked in, the map is told by its key: a mark
//! repaints the one Gebiet whose percent it moved, and nothing else.
use super::{
    bridge::{self, MlMap},
    layers::{self, Colors, AREAS, SIGNS},
    measure, signs,
    view::{colors, with},
};
use crate::{app::state::Ui, core::Core, model::overview};
use fm_client::Device;
use fm_domain::{Art, Gebiet, GebietId, World};
use leptos::prelude::*;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Between these zooms the houses of a Gebiet that shows them take over from its green.
/// (Whole steps: a value of its own for each Gebiet the map works out only there.)
pub(super) const HOUSES_FROM: [f64; 2] = [12.0, 13.0];
/// The edge, and of the Gebiet worked in (px).
const EDGE: [f64; 2] = [2.5, 3.5];
/// The edge of the Gebiet chosen in the feed.
const EDGE_CHOSEN: f64 = 6.0;

/// `yes` where the map was told `flag` of a Gebiet: `on`, it is the one worked in; `seen`, its houses are shown; `chosen`, it stands beside
/// the feed.
fn told(flag: &str, yes: Value, no: Value) -> Value {
    json!(["case", ["boolean", ["feature-state", flag], false], yes, no])
}

/// Whether its houses are shown and near enough to be seen, in place of `other`.
pub(super) fn near(seen: Value, other: Value) -> Value {
    told("seen", seen, other)
}

pub(super) fn fill(c: &Colors) -> Value {
    // the percent, or -1 while it is not known: then it stays as pale as the ground allows, and its sign says so
    let percent = json!(["coalesce", ["feature-state", "p"], -1]);
    let colour = json!(["interpolate", ["linear"], percent, 0, c.open, 25, c.done]);
    let strength = |full: f64| json!(["case", ["<", percent, 0], 0.06, ["interpolate", ["linear"], percent, 0, 0.14, 1, 0.16, 100, full]]);
    let (far, close) = (strength(0.62), strength(0.36));
    json!({"id": "areas-fill", "type": "fill", "source": AREAS, "paint": {
        "fill-color": ["interpolate", ["linear"], ["zoom"], HOUSES_FROM[0], colour, HOUSES_FROM[1], near(json!(["get", "color"]), colour.clone())],
        // close by, the streets and names of the street map count more than how far a neighbouring Gebiet is
        "fill-opacity": ["interpolate", ["linear"], ["zoom"], HOUSES_FROM[0], far, HOUSES_FROM[1], near(json!(0.06), far.clone()), 15, near(json!(0.06), far.clone()), 17, near(json!(0.06), close)]}})
}

pub(super) fn line() -> Value {
    let edge = |part: f64| told("chosen", json!(EDGE_CHOSEN * part), told("on", json!(EDGE[1] * part), json!(EDGE[0] * part)));
    json!({"id": "areas-line", "type": "line", "source": AREAS, "layout": {"line-join": "round"}, "paint": {
        "line-color": ["get", "color"], "line-width": edge(1.0),
        // inside its own outline: where two Gruppen meet, both colours are to be seen
        "line-offset": edge(0.5),
        "line-dasharray": ["case", ["==", ["get", "art"], "abholen"], ["literal", [2, 1.5]], ["literal", [1, 0]]]}})
}

/// A Gebiet as the map draws it, whatever is marked in it.
#[derive(Clone, Debug, PartialEq)]
struct Outline {
    key: GebietId,
    art: Art,
    color: &'static str,
    ring: Vec<[f64; 2]>,
    /// Collected in its parts: they say how far they are, it only shows its edge.
    parted: bool,
}

/// The Gebiete that are collected in in parts.
pub(super) fn mains(world: &World) -> BTreeSet<&GebietId> {
    world.gebiete.values().filter(|h| !h.deleted).filter_map(|h| h.value.parent.as_ref()).collect()
}

/// The Gebiete the person may know of.
fn outlines(world: &World) -> Vec<Outline> {
    let mains = mains(world);
    let live = world.gebiete.values().filter(|h| !h.deleted).map(|h| &h.value);
    live.map(|g| Outline {
        key: g.id.clone(),
        art: g.art,
        color: g.gruppe.as_ref().and_then(|id| world.gruppe(id)).map_or("#868e96", |gr| layers::gruppe_color(gr.color)),
        ring: g.ring.clone(),
        parted: mains.contains(&g.id),
    })
    .collect()
}

fn areas(outlines: &[Outline]) -> String {
    let feature = |o: &Outline| {
        let art = if o.art == Art::Abholen { "abholen" } else { "austeilen" };
        json!({"type": "Feature", "properties": {"key": o.key.as_str(), "color": o.color, "art": art},
            "geometry": {"type": "Polygon", "coordinates": [o.ring]}})
    };
    layers::collection(outlines.iter().map(feature).collect())
}

/// Where the signs stand. Where there is no room for all, the larger Gebiete keep theirs, and those handed out in before those collected in.
fn spots(outlines: &[Outline]) -> Vec<signs::Spot> {
    let mut signed: Vec<&Outline> = outlines.iter().filter(|o| !o.parted).collect();
    signed.sort_by_cached_key(|o| (o.art == Art::Abholen, std::cmp::Reverse(fm_area::area_m2(&o.ring).round() as u64)));
    signed.into_iter().enumerate().map(|(rank, o)| signs::Spot::of(o.key.clone(), &o.ring, rank)).collect()
}

/// How far each Gebiet is, in percent; `None`: not known here.
type Levels = BTreeMap<GebietId, Option<u32>>;

/// The Gebiet worked in, those whose houses are shown (that one too), and the one that stands beside the feed.
#[derive(Clone, Debug, Default, PartialEq)]
struct Open {
    on: Option<GebietId>,
    seen: BTreeSet<GebietId>,
    chosen: Option<GebietId>,
}

impl Open {
    fn flags(&self, key: &GebietId) -> Value {
        json!({"on": self.on.as_ref() == Some(key), "seen": self.seen.contains(key), "chosen": self.chosen.as_ref() == Some(key)})
    }
}

/// What the map was told last.
#[derive(Default)]
struct Told {
    outlines: Option<(u32, Arc<Vec<Outline>>)>,
    levels: Levels,
    open: Open,
    signs: signs::Drawn,
}

impl Told {
    fn tell(map: &MlMap, key: &GebietId, state: &Value) {
        [AREAS, SIGNS].iter().for_each(|source| bridge::tell(map, source, key.as_str(), &state.to_string()));
    }

    fn follow(mut self, map: &MlMap, at: (u32, Arc<Vec<Outline>>), levels: &Levels, open: Open, c: &Colors) -> Told {
        let same = self.outlines.as_ref().is_some_and(|(epoch, o)| *epoch == at.0 && Arc::ptr_eq(o, &at.1));
        if !same {
            // new outlines may have new keys: all of it once. The pictures of the signs the map still has, unless the style is a new one
            let signs = self.outlines.filter(|(epoch, _)| *epoch == at.0).map(|_| self.signs).unwrap_or_default();
            self = Told { signs, ..Told::default() };
            measure::feed(map, AREAS, &areas(&at.1));
            levels.values().for_each(|p| self.signs.draw(map, *p, c));
            measure::feed(map, SIGNS, &signs::data(&spots(&at.1), levels));
            // the map keeps what it was told of a key through new data, also of one that has parts now and is told no percent any more
            at.1.iter().for_each(|o| Self::tell(map, &o.key, &json!({"on": false, "seen": false, "chosen": false, "p": null})));
        }
        for (key, percent) in levels.iter().filter(|(key, p)| self.levels.get(*key) != Some(*p)) {
            bridge::tell(map, AREAS, key.as_str(), &json!({ "p": percent }).to_string());
            if same {
                self.signs.draw(map, *percent, c);
                signs::change(map, key, *percent);
            }
        }
        let known: BTreeSet<&GebietId> = [&self.open, &open].into_iter().flat_map(|o| o.seen.iter().chain(&o.on).chain(&o.chosen)).collect();
        for key in known.into_iter().filter(|key| self.open.flags(key) != open.flags(key)) {
            Self::tell(map, key, &open.flags(key));
        }
        Told { outlines: Some(at), levels: levels.clone(), open, signs: self.signs }
    }
}

/// Keep the Gebiete on the map as the device knows them.
pub fn follow(core: Core, ui: Ui, dark: Memo<bool>, epoch: RwSignal<u32>, city: Signal<Vec<GebietId>>) {
    let drawn = Memo::new(move |_| core.read(|i| outlines(i.device.world())).unwrap_or_default());
    let drawn = Memo::new(move |_| Arc::new(drawn.get()));
    let aufgabe = Memo::new(move |_| ui.feeding.with(|f| f.as_ref().map(|f| f.aufgabe)));
    let levels = Memo::new(move |_| {
        let aufgabe = aufgabe.get();
        let far = |device: &Device, g: &Gebiet| match aufgabe {
            Some(aufgabe) => overview::progress_in(device, g, aufgabe),
            None => overview::progress(device, g),
        };
        let of = |o: &Outline| core.peek(|i| i.device.world().gebiet(&o.key).map(|g| far(&i.device, g).map(|p| p.percent()))).flatten();
        core.rev.track();
        drawn.with(|all| all.iter().filter(|o| !o.parted).filter_map(|o| Some((o.key.clone(), of(o)?))).collect::<Levels>())
    });
    Effect::new(move |told: Option<Told>| {
        let at = (epoch.get(), drawn.get());
        let on = ui.working.get();
        let chosen = ui.feeding.with(|f| f.as_ref().and_then(|f| f.gebiet.clone()));
        let open = Open { seen: city.get().into_iter().chain(on.clone()).collect(), on, chosen };
        let told = told.unwrap_or_default();
        // (no map yet, or it is in use: `epoch` moves when it is there)
        levels.with(|levels| with(|h| told.follow(&h.map, at, levels, open, colors(dark.get_untracked())))).unwrap_or_default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(key: &str, art: Art, side: f64, parted: bool) -> Outline {
        Outline { key: GebietId::new(key), art, color: "#4f7cff", ring: vec![[0.0, 0.0], [side, 0.0], [side, side], [0.0, side], [0.0, 0.0]], parted }
    }

    #[test]
    fn what_a_mark_moves_is_not_in_the_data_of_the_outlines() {
        let v: Value = serde_json::from_str(&areas(&[outline("a", Art::Austeilen, 0.01, false)])).unwrap();
        let has: Vec<&String> = v["features"][0]["properties"].as_object().unwrap().keys().collect();
        assert_eq!(has, ["art", "color", "key"]);
        assert!(fill(&layers::LIGHT).to_string().contains(r#"["feature-state","p"]"#));
    }

    #[test]
    fn a_large_gebiet_keeps_its_sign_and_one_with_parts_has_none() {
        let all = [
            outline("holen", Art::Abholen, 0.05, false),
            outline("klein", Art::Austeilen, 0.01, false),
            outline("gross", Art::Austeilen, 0.02, false),
            outline("haupt", Art::Abholen, 0.09, true),
        ];
        let got: Vec<(String, usize)> = spots(&all).into_iter().map(|s| (s.key.to_string(), s.rank)).collect();
        assert_eq!(got, [("gross".into(), 0), ("klein".into(), 1), ("holen".into(), 2)]);
    }
}
