//! The state of the interface (not of the data, which is the core's): where the person is, which tool is in the hand, which sheet is open.
//! All of it is signals in one `Copy` handle, so every closure can hold it.
use crate::ui::{Snack, Theme};
use fm_domain::{Aufgabe, GebietId, Key, Status};
use leptos::prelude::*;

/// What a finger on the map does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Looks: a tap opens what was tapped.
    #[default]
    Look,
    /// A tap sets the house (or the whole street piece) to the chosen status; a second tap takes it back.
    Tap,
    /// A stroke sets every house it passes.
    Brush,
    /// Two taps set every house of the street between them.
    Walk,
    /// A loop sets every house inside it.
    Lasso,
}

impl Tool {
    /// Tools that draw with one finger or the mouse, once it has rested a moment.
    pub fn strokes(self) -> bool {
        matches!(self, Tool::Brush | Tool::Lasso)
    }
}

/// What kind of screen. A phone and a tablet (up to iPad size) share the mobile layout: the map, the search on top, the tiles at the bottom start
/// as the way to the places, each a page of its own (owner, 2026-11-29: a tablet is used like a phone; FEATURES.md N). A desktop has a rail, a list
/// beside the map and details in a column at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Phone,
    Desktop,
}

impl Form {
    pub fn of_width(px: f64) -> Form {
        if px < 1200.0 {
            Form::Phone
        } else {
            Form::Desktop
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioTab {
    #[default]
    Gebiete,
    Laeufe,
    Personen,
}

/// A part of the page of a Gruppe, each a page of its own.
#[derive(Clone, Debug, PartialEq)]
pub enum Teil {
    /// The way to the others.
    Start,
    Personen,
    /// One of them, by the id of the person.
    Person(String),
    /// Taking them out of it.
    Entfernen(String),
    /// What its Members may do (W7).
    Rechte,
    Link,
    /// Another code for its link.
    LinkNeu,
    Gebiete,
    /// Its name and colour.
    Bearbeiten,
    Loeschen,
}

/// The sheet that is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Gebiet(GebietId),
    /// The notes of a Gebiet (P8).
    Notes(GebietId),
    /// The page of a Gruppe (P2), or one part of it.
    Gruppe(fm_domain::GruppeId, Teil),
    /// The page of a Lauf (FEATURES.md P6).
    Lauf(fm_domain::LaufId),
    /// Correct it: name, whether it counts; and delete it (W7b).
    LaufEdit(fm_domain::LaufId),
    LaufRemove(fm_domain::LaufId),
    House(GebietId, Key),
    Settings,
    Help,
    /// How to put the app on the device, for each kind of device.
    Install,
    /// What the app knows about itself (FEATURES.md P1, as v5).
    Diagnose,
    /// Report a problem or an idea, and what goes along (FEATURES.md W10).
    Melden,
    MeldenBereich,
    MeldenLog,
    /// What was reported in this Aktion, only of one Bereich if wanted, one of it by its id, and its log.
    Meldungen,
    MeldungenBereich,
    Meldung(String),
    MeldungLog(String),
    /// Invite people: whom, where to, how long the link holds, and the link (P5).
    Invite,
    /// Its QR code and short code, to be held out to somebody.
    InviteQr,
    /// Join with a code, typed or scanned.
    Join,
    /// Name and Gruppe of a Gebiet just drawn.
    SaveDrawing,
    /// Start a Lauf in a Gebiet, and go marking in it at once (FEATURES.md N5).
    StartLauf(GebietId),
    /// How far everybody is (FEATURES.md W11).
    Fortschritt,
    /// How one Gebiet got there, in one task.
    Verlauf(fm_domain::BlattId),
    /// What the Läufe took, for the Leitung.
    Auswertung,
}

/// What the feed of a desktop shows, for the map beside it: every Gebiet as far as it is in this task, and the chosen one.
#[derive(Clone, Debug, PartialEq)]
pub struct Feeding {
    pub aufgabe: Aufgabe,
    pub gebiet: Option<GebietId>,
}

/// What the map is asked to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Camera {
    /// Show this box: west, south, east, north.
    Fit([f64; 4]),
    ZoomIn,
    ZoomOut,
    North,
    /// Keep the zoom (at least close enough to see houses) and put this point in the middle.
    Center([f64; 2]),
}

/// Where the device is, on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locate {
    Off,
    /// Asked, no position yet.
    Seeking,
    /// Shown; the map was moved away from it.
    Shown,
    /// Shown, and the map keeps it in the middle.
    Following,
}

/// What the marking bar has unfolded into (it is one row either way).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picker {
    Status,
    Tool,
}

/// A short word over the marking bar about what just happened (how many houses, taken back). It rises and fades by itself; `seq` starts it
/// again when the same thing happens twice.
#[derive(Clone, Debug, PartialEq)]
pub struct Flash {
    pub seq: u32,
    pub text: String,
    pub status: Option<Status>,
    /// Something that went well (a note while working, FEATURES.md U9): light, with a check.
    pub quiet: bool,
}

/// One step that can be taken back: the statuses the keys had before.
#[derive(Clone, Debug, PartialEq)]
pub struct Undo {
    pub gebiet: GebietId,
    pub before: Vec<(Key, Status)>,
}

#[derive(Clone, Copy)]
pub struct Ui {
    /// The Gebiet being worked in: its houses are on the map and the tools act on them.
    pub working: RwSignal<Option<GebietId>>,
    pub tool: RwSignal<Tool>,
    /// The status the tools set.
    pub paint: RwSignal<Status>,
    /// How the tools take streets and houses (P10).
    pub marking: RwSignal<super::marking::Marking>,
    pub place: RwSignal<Option<Place>>,
    pub feeding: RwSignal<Option<Feeding>>,
    /// The places that led to the open one, the nearest last: the way back goes through them one by one.
    pub trail: RwSignal<Vec<Place>>,
    /// How far down the places of the way were scrolled, and how far the open one starts.
    pub scrolled: StoredValue<Vec<(Place, i32)>>,
    /// The points of a Gebiet being drawn.
    pub drawing: RwSignal<Option<Vec<[f64; 2]>>>,
    /// The drawing is a new outline of this Gebiet (P4), not a new Gebiet.
    pub reshaping: RwSignal<Option<GebietId>>,
    /// The code of an invitation a link brought, for the first screen to redeem, and the way such a link still has to go
    /// (`app/arrive.rs`).
    pub invited: RwSignal<Option<String>>,
    pub arriving: RwSignal<Option<super::arrive::Arriving>>,
    /// Whom the person is inviting, and the links made for it.
    pub inviting: super::inviting::Inviting,
    /// The drawing is a part of this collecting area (Abholen, P9).
    pub part_of: RwSignal<Option<GebietId>>,
    /// Strecke (as in v5): the street pieces tapped, in order, and houses tapped one by one (their keys). The way between the pieces and
    /// their houses are shown, and set together with "Setzen".
    pub walk: RwSignal<Vec<Key>>,
    /// The house whose sheet is open.
    pub selected: RwSignal<Option<Key>>,
    pub undo: RwSignal<Vec<Undo>>,
    pub snack: RwSignal<Option<Snack>>,
    pub theme: RwSignal<Theme>,
    /// The scheme in effect now (the choice, or what the device asks for).
    pub dark: RwSignal<bool>,
    pub studio_tab: RwSignal<StudioTab>,
    /// The screen is wide enough for sheets at the side (tablet and desktop).
    pub wide: RwSignal<bool>,
    pub form: RwSignal<Form>,
    /// The bar for working sits under the left thumb instead of the right one.
    pub left_hand: RwSignal<bool>,
    /// The houses of every Gebiet on the screen are shown, not only of the one worked in (FEATURES.md N9).
    pub all_houses: RwSignal<bool>,
    /// The street map under the Gebiete is shown (P1).
    pub basemap: RwSignal<bool>,
    /// The screen stays on while marking (P1).
    pub awake: RwSignal<bool>,
    pub search: RwSignal<String>,
    pub searching: RwSignal<bool>,
    pub camera: RwSignal<Option<Camera>>,
    /// The map is turned away from north: only then is there a compass (FEATURES.md N6).
    pub rotated: RwSignal<bool>,
    /// Everything floating is put away: a tap on an empty spot of the map gives the screen to the map, the next one brings it back (N7).
    pub bare: RwSignal<bool>,
    /// The card of the marker button is open (which Gebiet, which Lauf; FEATURES.md N5).
    pub choosing: RwSignal<bool>,
    /// The tiles are open over their button (a phone has them as its menu, `screens/kacheln.rs`).
    pub menu: RwSignal<bool>,
    /// The whole seconds on the clock of the own Lauf (`model/uhr.rs`): changes exactly when what counts on the screen has to.
    pub second: RwSignal<Option<u64>>,
    /// The words that filter the list on show (FEATURES.md U11); empty: all of it.
    pub filter: RwSignal<String>,
    /// The marking bar is unfolded into the statuses or the tools.
    pub picker: RwSignal<Option<Picker>>,
    /// A finger works on the map (a stroke, a drag): the bars step back.
    pub gesture: RwSignal<bool>,
    /// The line a finger draws right now with Wischen or Lasso.
    pub stroke: RwSignal<Vec<[f64; 2]>>,
    pub flash: RwSignal<Option<Flash>>,
    /// The quiet word about something that went well (`note`), with a counter so that the same words twice show twice.
    pub noted: RwSignal<Option<(u32, String)>>,
    /// A list is shown: on a phone as a page over the map, on a tablet or desktop as a panel beside it.
    pub studio: RwSignal<bool>,
    pub locate: RwSignal<Locate>,
    /// The device's position while it is shown.
    pub me: RwSignal<Option<super::locate::Fix>>,
}

impl Ui {
    pub fn new(theme: Theme) -> Ui {
        Ui {
            working: RwSignal::new(None),
            tool: RwSignal::new(Tool::Look),
            paint: RwSignal::new(Status::Completed),
            marking: RwSignal::new(super::marking::Marking::kept()),
            place: RwSignal::new(None),
            feeding: RwSignal::new(None),
            trail: RwSignal::new(Vec::new()),
            scrolled: StoredValue::new(Vec::new()),
            drawing: RwSignal::new(None),
            reshaping: RwSignal::new(None),
            invited: RwSignal::new(None),
            arriving: RwSignal::new(None),
            inviting: Default::default(),
            part_of: RwSignal::new(None),
            walk: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            undo: RwSignal::new(Vec::new()),
            snack: RwSignal::new(None),
            theme: RwSignal::new(theme),
            dark: RwSignal::new(false),
            studio_tab: RwSignal::new(StudioTab::Gebiete),
            wide: RwSignal::new(false),
            form: RwSignal::new(Form::Phone),
            left_hand: RwSignal::new(crate::platform::kept("fm-hand").as_deref() == Some("left")),
            all_houses: RwSignal::new(crate::platform::all_houses_wanted()),
            basemap: RwSignal::new(crate::platform::basemap_wanted()),
            awake: RwSignal::new(crate::platform::awake_wanted()),
            search: RwSignal::new(String::new()),
            searching: RwSignal::new(false),
            camera: RwSignal::new(None),
            picker: RwSignal::new(None),
            filter: RwSignal::new(String::new()),
            choosing: RwSignal::new(false),
            menu: RwSignal::new(false),
            second: RwSignal::new(None),
            rotated: RwSignal::new(false),
            bare: RwSignal::new(false),
            gesture: RwSignal::new(false),
            stroke: RwSignal::new(Vec::new()),
            flash: RwSignal::new(None),
            noted: RwSignal::new(None),
            studio: RwSignal::new(false),
            locate: RwSignal::new(Locate::Off),
            me: RwSignal::new(None),
        }
    }

    /// A message: for what went wrong. It can be reported, stays a few seconds and can be closed.
    pub fn say(self, text: impl Into<String>) {
        self.snack.set(Some(Snack::say(text)));
    }

    /// Something the person has to know, and no fault: nothing there to report.
    pub fn tell(self, text: impl Into<String>) {
        self.snack.set(Some(Snack::tell(text)));
    }

    /// Something went well: a small light bubble that leaves by itself, or, while working, a word over the bench (FEATURES.md U9: messages
    /// only for errors and what can be taken back).
    pub fn note(self, text: impl Into<String>) {
        let text = text.into();
        if self.working.with_untracked(Option::is_some) {
            let seq = self.flash.with_untracked(|f| f.as_ref().map_or(0, |f| f.seq.wrapping_add(1)));
            self.flash.set(Some(Flash { seq, text, status: None, quiet: true }));
            // a note still standing goes at once (the two would stand on each other)
            self.noted.update(|n| *n = n.take().map(|(seq, _)| (seq.wrapping_add(1), String::new())));
        } else {
            let seq = self.noted.with_untracked(|n| n.as_ref().map_or(0, |n| n.0.wrapping_add(1)));
            self.noted.set(Some((seq, text)));
        }
    }

    /// Say over the marking bar what just happened, briefly.
    pub fn flash(self, text: impl Into<String>, status: Option<Status>) {
        let seq = self.flash.with_untracked(|f| f.as_ref().map_or(0, |f| f.seq.wrapping_add(1)));
        self.flash.set(Some(Flash { seq, text: text.into(), status, quiet: false }));
    }

    pub fn show(self, place: Place) {
        // the kind of place only (never which Gebiet or house), as a step of the report
        let kind = format!("{place:?}");
        fm_diag::breadcrumb(&format!("open.{}", kind.split(['(', ' ', '{']).next().unwrap_or("").to_lowercase()), None);
        let now = self.place.get_untracked();
        if let Some(now) = now.clone().filter(|now| now != &place) {
            self.scrolled.update_value(|s| {
                s.retain(|(at, _)| at != &now && at != &place);
                s.push((now, crate::platform::focus::scrolled()));
            });
        }
        self.trail.update(|t| step(t, now, &place));
        self.stand_at(place);
    }

    /// Open a place that is no step on from the open one: chosen in the rail, in a list beside the map, on the map or in the search.
    pub fn enter(self, place: Place) {
        self.place.set(None);
        self.trail.set(Vec::new());
        self.scrolled.set_value(Vec::new());
        self.show(place);
    }

    /// How far down the open place starts: where the person left it when they come back to it, else at its top.
    pub fn starts_at(self) -> i32 {
        self.place.with_untracked(|p| self.scrolled.with_value(|s| s.iter().find(|(at, _)| Some(at) == p.as_ref()).map_or(0, |(_, y)| *y)))
    }

    fn stand_at(self, place: Place) {
        self.selected.set(marked(&place));
        self.place.set(Some(place));
    }

    /// Fold or unfold the bench.
    pub fn pick(self, p: Option<Picker>) {
        if self.picker.get_untracked() != p {
            self.picker.set(p);
        }
    }

    /// One step back: to the place that led here, or out of the last one.
    pub fn back(self) {
        match self.trail.try_update(Vec::pop).flatten() {
            Some(place) => {
                fm_diag::breadcrumb("back", None);
                self.stand_at(place);
            }
            None => self.close(),
        }
    }

    /// Back from something that is not there any more, past the places that were about it (`gone`).
    pub fn leave(self, gone: impl Fn(&Place) -> bool) {
        self.trail.update(|t| t.retain(|place| !gone(place)));
        self.back();
    }

    pub fn close(self) {
        fm_diag::breadcrumb("close", None);
        self.trail.set(Vec::new());
        self.scrolled.set_value(Vec::new());
        self.place.set(None);
        self.selected.set(None);
    }

    /// A sheet leaves the map in view beside or above it: on a phone only the one of a house, everything else is a page over it.
    pub fn sheet_open(self) -> bool {
        self.place.with_untracked(|p| matches!((p, self.form.get_untracked()), (Some(Place::House(..)), _) | (Some(_), Form::Desktop)))
    }

    /// The feed stands wide beside the map of a desktop, with the timeline of one Gebiet next to it.
    pub fn spread(self) -> bool {
        self.form.get() == Form::Desktop && self.place.with(|p| p == &Some(Place::Fortschritt))
    }

    /// The list is there to see. On a desktop it steps aside for the feed, and for what was opened from it.
    pub fn list_shown(self) -> bool {
        let feed = || self.place.with(|p| p == &Some(Place::Fortschritt)) || self.trail.with(|t| t.contains(&Place::Fortschritt));
        self.studio.get() && !(self.form.get() == Form::Desktop && feed())
    }

    /// Something else has the screen: a page, a list, the search, the card of the marker, or work on the map.
    pub fn elsewhere(self) -> bool {
        [self.searching, self.choosing, self.studio].iter().any(|s| s.get()) || self.place.with(Option::is_some) || self.busy()
    }

    /// Marking or drawing: the bench has the bottom of the map.
    pub fn busy(self) -> bool {
        self.working.with(Option::is_some) || self.drawing.with(Option::is_some)
    }

    /// The open place lies over the whole screen: nothing under it can be reached.
    pub fn covered(self) -> bool {
        self.form.get() == Form::Phone && self.place.with(|p| p.as_ref().is_some_and(|p| !matches!(p, Place::House(..))))
    }

    /// To the map: on a phone everything lies over it.
    pub fn to_map(self) {
        self.close();
        if self.form.get_untracked() == Form::Phone {
            self.studio.set(false);
        }
    }
}

/// The house on the map that is marked is always the one whose sheet is open.
fn marked(place: &Place) -> Option<Key> {
    match place {
        Place::House(_, key) => Some(key.clone()),
        _ => None,
    }
}

/// The way back when `next` opens over `now`. A place that is on the way already is gone back to, so two places that lead to each other do not
/// make it longer and longer; one house after the other is a look around on the map, not a way.
fn step(trail: &mut Vec<Place>, now: Option<Place>, next: &Place) {
    if let Some(at) = trail.iter().position(|p| p == next) {
        trail.truncate(at);
    } else if let Some(now) = now.filter(|now| now != next && !matches!((now, next), (Place::House(..), Place::House(..)))) {
        trail.push(now);
    }
}

#[cfg(test)]
mod tests {
    use super::{marked, step, Form, Place};
    use fm_domain::{GebietId, Key, LaufId};

    #[test]
    fn the_way_back_is_the_way_here() {
        let (gebiet, lauf) = (Place::Gebiet(GebietId::new("g")), Place::Lauf(LaufId::new("l")));
        let mut trail = Vec::new();
        step(&mut trail, None, &gebiet);
        assert!(trail.is_empty(), "from the map: back is the map");
        step(&mut trail, Some(gebiet.clone()), &gebiet);
        assert!(trail.is_empty(), "the same place again is no step");
        step(&mut trail, Some(gebiet.clone()), &lauf);
        assert_eq!(trail, vec![gebiet.clone()]);
        step(&mut trail, Some(lauf.clone()), &gebiet);
        assert!(trail.is_empty(), "to where one came from is a step back, not a longer way");
        step(&mut trail, Some(Place::Fortschritt), &gebiet);
        step(&mut trail, Some(gebiet.clone()), &lauf);
        assert_eq!(trail, vec![Place::Fortschritt, gebiet.clone()]);
        step(&mut trail, Some(lauf), &gebiet);
        assert_eq!(trail, vec![Place::Fortschritt], "and only as far as that");
    }

    #[test]
    fn houses_in_a_row_are_no_way() {
        let house = |k: &str| Place::House(GebietId::new("g"), Key::new(k));
        let mut trail = Vec::new();
        step(&mut trail, Some(house("a")), &house("b"));
        assert!(trail.is_empty());
    }

    #[test]
    fn the_marked_house_is_the_open_one() {
        assert_eq!(marked(&Place::House(GebietId::new("g"), Key::new("a"))), Some(Key::new("a")));
        assert_eq!(marked(&Place::Gebiet(GebietId::new("g"))), None);
    }

    #[test]
    fn two_forms_by_width() {
        assert_eq!(Form::of_width(390.0), Form::Phone);
        assert_eq!(Form::of_width(599.0), Form::Phone);
        assert_eq!(Form::of_width(820.0), Form::Phone, "an iPad is used like a phone");
        assert_eq!(Form::of_width(1199.0), Form::Phone);
        assert_eq!(Form::of_width(1200.0), Form::Desktop);
    }
}
