//! The houses of all Gebiete (FEATURES.md N9): switched on by the person, and then shown wherever the map is near enough. Only what is on the
//! screen is loaded, so a city of 30,000 houses costs what one looks at: from afar the Gebiete say by their green how far they are.
use super::areas;
use crate::{app::state::Ui, core::Core, text::t};
use fm_domain::{Art, BlattId, GebietId};
use fm_field::geo::Bounds;
use fm_rights::{Action, Aufgabe};
use leptos::prelude::*;
use std::time::Duration;

/// With more Gebiete on the screen than this their houses are not shown: each is a question to the server, and its houses are dots by then.
const AT_MOST: usize = 40;
/// So many are kept of those the map has moved away from (these included): back again they are there at once.
const KEPT: usize = 60;
/// What becomes ready within this time goes onto the map together: every time, all the tiles on the screen are made anew.
const TOGETHER: Duration = Duration::from_millis(150);

/// So many are put together at the same time.
const AT_ONCE: usize = 3;

/// What of the world is on the screen, and the zoom it is seen at.
pub type Screen = (Bounds, f64);

/// What the screen asks for.
#[derive(Clone, Debug, PartialEq)]
enum Wish {
    Off,
    /// Too many Gebiete on the screen, or too far away for any house.
    TooFar,
    These(Vec<GebietId>),
}

/// The Gebiete whose houses the person may see, with the box around each: those of one task, for where people distribute and where they
/// collect lies over each other. That of the Gebiet worked in, or the one that is under way.
fn readable(core: Core, working: Option<&GebietId>) -> Vec<(GebietId, Bounds)> {
    core.peek(|i| {
        let (device, now) = (&i.device, crate::core::now());
        let world = device.world();
        let mains = areas::mains(world);
        let of = |art: Art| -> Vec<(GebietId, Bounds)> {
            let live = world.gebiete.values().filter(|h| !h.deleted).map(|h| &h.value);
            live.filter(|g| g.art == art && !mains.contains(&g.id) && g.map.is_some())
                .filter(|g| device.may_in(Action::Read, &BlattId::own(&g.id), now))
                .map(|g| (g.id.clone(), Bounds::of(&g.ring)))
                .collect()
        };
        let first = working.and_then(|g| world.gebiet(g)).map(|g| g.art).unwrap_or_else(|| {
            let collects = world.rahmen.runs(Aufgabe::Einsammeln) && !world.rahmen.runs(Aufgabe::Verteilen);
            if collects {
                Art::Abholen
            } else {
                Art::Austeilen
            }
        });
        let there = of(first);
        if there.is_empty() && working.is_none() {
            of(if first == Art::Abholen { Art::Austeilen } else { Art::Abholen })
        } else {
            there
        }
    })
    .unwrap_or_default()
}

fn on_screen(all: &[(GebietId, Bounds)], (screen, zoom): &Screen) -> Wish {
    if *zoom < f64::from(fm_tiles::FIRST_ZOOM) {
        return Wish::TooFar;
    }
    let these: Vec<GebietId> = all.iter().filter(|(_, b)| b.meets(screen)).map(|(g, _)| g.clone()).collect();
    if these.len() > AT_MOST {
        Wish::TooFar
    } else {
        Wish::These(these)
    }
}

/// The Gebiete to hold now: those on the screen, then those held before, the latest first.
fn keep(these: &[GebietId], before: &[GebietId]) -> Vec<GebietId> {
    let old = before.iter().filter(|g| !these.contains(g));
    these.iter().chain(old).take(KEPT.max(these.len())).cloned().collect()
}

/// Hold the marks of the Gebiete of `now` in the stead of those of `before`.
fn hold(core: Core, before: &[GebietId], now: &[GebietId]) {
    let without = |all: &[GebietId], other: &[GebietId]| all.iter().filter(|g| !other.contains(g)).map(BlattId::own).collect::<Vec<_>>();
    core.look_at(&without(now, before), &without(before, now));
}

/// The Gebiete whose houses are shown besides those of the one worked in: they are here, with their marks.
pub fn follow(core: Core, ui: Ui, screen: RwSignal<Option<Screen>>) -> Signal<Vec<GebietId>> {
    let on = ui.all_houses;
    let all = Memo::new(move |_| {
        core.rev.track();
        if on.get() {
            readable(core, ui.working.get().as_ref())
        } else {
            Vec::new()
        }
    });
    let wish = Memo::new(move |_| match (on.get(), screen.get()) {
        (true, Some(screen)) => all.with(|all| on_screen(all, &screen)),
        _ => Wish::Off,
    });

    // hold the marks of what is wanted, and let go of what was left behind
    let held = RwSignal::new(Vec::<GebietId>::new());
    Effect::new(move |_| {
        let before = held.get_untracked();
        // (one that is not for the person any more goes, wherever it is: should it come back, it is asked for anew)
        let still: Vec<GebietId> = all.with(|all| before.iter().filter(|g| all.iter().any(|(a, _)| a == *g)).cloned().collect());
        let now = match wish.get() {
            Wish::Off => Vec::new(),
            Wish::TooFar => still,
            Wish::These(these) => keep(&these, &still),
        };
        if now != before {
            hold(core, &before, &now);
            held.set(now);
        }
    });
    on_cleanup(move || hold(core, &held.get_untracked(), &[]));

    let shown = RwSignal::new(Vec::<GebietId>::new());
    let ready = move || -> Vec<GebietId> {
        // (asked for while few are under way: each brings its houses over to this thread, and a finger comes in between)
        let here = |g: &GebietId| {
            (core.has_ground(g) || core.grounding() < AT_ONCE)
                && core.ground(g).is_some()
                // (one that is shown stays while its marks are fetched anew)
                && (shown.with_untracked(|shown| shown.contains(g)) || core.peek(|i| i.device.holds_sheet(&BlattId::own(g))).unwrap_or(false))
        };
        let mut ready: Vec<GebietId> = held.with_untracked(|held| held.iter().filter(|g| here(g)).cloned().collect());
        // (in an order of their own: which was looked at last is no reason to make the tiles anew)
        ready.sort();
        ready
    };
    let waiting = StoredValue::new(false);
    Effect::new(move |_| {
        core.rev.track();
        held.track();
        if !matches!(wish.get(), Wish::These(_)) {
            if !shown.with_untracked(Vec::is_empty) {
                shown.set(Vec::new());
            }
            return;
        }
        if ready() == shown.get_untracked() || waiting.get_value() {
            return;
        }
        waiting.set_value(true);
        set_timeout(
            move || {
                // (the map may be gone by now)
                if waiting.try_set_value(false).is_none() && matches!(wish.try_get_untracked(), Some(Wish::These(_))) {
                    shown.set(ready());
                }
            },
            TOGETHER,
        );
    });

    // switched on where nothing can come of it yet: say what is to be done
    Effect::new(move |was: Option<bool>| {
        let now = on.get();
        if was == Some(false) && now && wish.get_untracked() == Wish::TooFar {
            ui.note(t().karte_haeuser_naeher());
        }
        now
    });
    shown.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(names: &[&str]) -> Vec<GebietId> {
        names.iter().map(|n| GebietId::new(*n)).collect()
    }

    fn row(n: usize) -> Vec<(GebietId, Bounds)> {
        (0..n).map(|i| (GebietId::new(format!("g{i:03}")), Bounds { min: [i as f64, 0.0], max: [i as f64 + 1.0, 1.0] })).collect()
    }

    #[test]
    fn only_what_is_on_the_screen_and_nothing_from_afar() {
        let near = (Bounds { min: [1.5, 0.2], max: [3.5, 0.4] }, 16.0);
        assert_eq!(on_screen(&row(100), &near), Wish::These(ids(&["g001", "g002", "g003"])));
        let far = (Bounds { min: [-1.0, -1.0], max: [200.0, 2.0] }, 12.0);
        assert_eq!(on_screen(&row(AT_MOST), &far), Wish::These(row(AT_MOST).into_iter().map(|(g, _)| g).collect()));
        assert_eq!(on_screen(&row(AT_MOST + 1), &far), Wish::TooFar);
        // where the map draws no house, few Gebiete are too far away as well
        assert_eq!(on_screen(&row(3), &(far.0, 11.9)), Wish::TooFar);
    }

    #[test]
    fn what_was_left_last_stays_longest() {
        assert_eq!(keep(&ids(&["c", "d"]), &ids(&["b", "c", "a"])), ids(&["c", "d", "b", "a"]));
        let before: Vec<GebietId> = row(KEPT).into_iter().map(|(g, _)| g).collect();
        let now = keep(&ids(&["x"]), &before);
        assert_eq!((now.len(), &now[0], &now[KEPT - 1]), (KEPT, &GebietId::new("x"), &before[KEPT - 2]));
    }
}
