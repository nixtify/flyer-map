//! What the way back of the device (a gesture on Android, the arrow of a browser) takes back, one step at a time: work on the map, the list
//! that lies over the map of a phone, an open place and the places that led to it, the card of the marker, the tiles, the search. A dialog
//! says so itself (`ui::Dialog`).
use super::{actions, state::Ui};
use crate::{core::Core, platform::back::closes};
use leptos::prelude::*;

/// So many taps have a step of their own in the history. A browser keeps about 50 steps, and there has to be room for what opens over the map.
const TAPS: usize = 30;

pub fn watch(core: Core, ui: Ui) {
    let one = |open: RwSignal<bool>| closes(Signal::derive(move || usize::from(open.get())), move || open.set(false));
    marking(core, ui);
    drawing(ui);
    closes(Signal::derive(move || usize::from(ui.listed())), move || ui.close_list());
    closes(Signal::derive(move || ui.place.with(|p| p.as_ref().map_or(0, |_| 1 + ui.trail.with(Vec::len)))), move || ui.back());
    closes(Signal::derive(move || usize::from(ui.choosing.get()) + usize::from(ui.at_second())), move || ui.back_in_card());
    one(ui.menu);
    one(ui.searching);
}

/// The taps of one piece of work: how many there are, and how many of them have a step in the history.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taps {
    count: usize,
    /// The corners an outline came with, as long as they are there. They are no steps.
    came_with: usize,
    steps: usize,
}

impl Taps {
    fn begin(count: usize) -> Taps {
        Taps { count, came_with: count, steps: 0 }
    }

    /// A tap has a step while there is room. A step that was gone back is only filled up again by the next tap: a browser passes over a step
    /// that is added without one.
    fn now(self, count: usize) -> Taps {
        let came_with = self.came_with.min(count);
        let steps = if count > self.count { (self.steps + count - self.count).min(TAPS) } else { self.steps.saturating_sub(self.count - count) };
        Taps { count, came_with, steps: steps.min(count - came_with) }
    }

    fn own(self) -> usize {
        self.count - self.came_with
    }
}

/// What is tapped in a piece of work, kept in `kept` where another language does not reach (it makes the screens anew).
fn taps(kept: StoredValue<Option<Taps>>, count: impl Fn() -> Option<usize> + Send + Sync + 'static) -> Memo<Option<Taps>> {
    Memo::new(move |_| {
        let now = count().map(|n| kept.get_value().unwrap_or(Taps::begin(n)).now(n));
        kept.set_value(now);
        now
    })
}

/// The work itself is a step, the first one: it stays as long as there is something of one's own to take back.
fn steps(taps: Memo<Option<Taps>>) -> Signal<usize> {
    Signal::derive(move || taps.get().map_or(0, |t| 1 + t.steps))
}

/// Marking: the unfolded bar, the taps of a Strecke that is not set yet, then done, as with "Fertig" (what is marked is marked).
fn marking(core: Core, ui: Ui) {
    let taps = taps(ui.walk_taps, move || ui.working.with(Option::is_some).then(|| ui.walk.with(Vec::len)));
    closes(steps(taps), move || {
        if ui.walk.with_untracked(Vec::is_empty) {
            actions::stop_working(core, ui);
        } else {
            ui.walk.update(|taps| {
                let _ = taps.pop();
            });
        }
    });
    closes(Signal::derive(move || usize::from(ui.picker.with(Option::is_some))), move || ui.pick(None));
}

/// Drawing: the corners set, the latest first, then the drawing.
fn drawing(ui: Ui) {
    let taps = taps(ui.drawing_taps, move || ui.drawing.with(|d| d.as_ref().map(Vec::len)));
    closes(steps(taps), move || {
        if taps.get_untracked().is_some_and(|t| t.own() > 0) {
            ui.drawing.update(|d| {
                let _ = d.as_mut().and_then(Vec::pop);
            });
        } else {
            ui.drawing.set(None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{Taps, TAPS};

    #[test]
    fn every_tap_is_a_step_while_there_is_room() {
        let mut taps = Taps::begin(0);
        for n in 1..=TAPS + 10 {
            taps = taps.now(n);
            assert_eq!(taps.steps, n.min(TAPS));
        }
        // gone back: no step comes in for it, only with the next tap
        taps = taps.now(TAPS + 9);
        assert_eq!(taps.steps, TAPS - 1);
        taps = taps.now(TAPS + 10);
        assert_eq!(taps.steps, TAPS);
        // all the steps gone back: what is left is still the person's own
        for n in (0..TAPS + 10).rev() {
            taps = taps.now(n);
            assert_eq!((taps.steps, taps.own()), (n.saturating_sub(10), n));
        }
    }

    #[test]
    fn the_corners_an_outline_came_with_are_no_steps() {
        let taps = Taps::begin(6);
        assert_eq!((taps.now(6).steps, taps.now(6).own()), (0, 0));
        assert_eq!((taps.now(8).steps, taps.now(8).own()), (2, 2));
        assert_eq!((taps.now(4).steps, taps.now(4).now(5).own()), (0, 1), "two of its own taken away, then one set");
        assert_eq!(taps.now(0).now(3).own(), 3, "drawn anew");
    }
}
