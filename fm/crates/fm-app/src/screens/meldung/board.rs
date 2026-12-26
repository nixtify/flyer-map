//! The list of the Meldungen as long as it is open: what was loaded and searched is still there after reading one of them. It lives
//! beside the pages, so an answer that comes when its page is left still reaches it.
use crate::{
    app::state::{Place, Ui},
    core::{
        meldung::{self, Filter, Not, Reported, Whole},
        Core,
    },
    text::t,
};
use leptos::{prelude::*, task::spawn_local};
use std::{cell::RefCell, collections::HashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    Looking,
    Here,
    Failed,
}

/// The Meldung that is open, on its own page or beside the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub id: String,
    /// `None`: asked, no answer yet.
    pub got: Option<Result<Whole, Not>>,
    /// Beside the list: its log stands there instead.
    pub log: bool,
}

#[derive(Clone)]
pub struct Board {
    /// The person and the Aktion.
    whose: (String, String),
    pub list: ArcRwSignal<Vec<Reported>>,
    pub filter: ArcRwSignal<Filter>,
    /// Counts the filters: an answer that was asked for under an earlier one is not wanted any more.
    turn: ArcRwSignal<u32>,
    /// There is something to filter: some Meldung was there.
    pub any: ArcRwSignal<bool>,
    pub next: ArcRwSignal<Option<String>>,
    pub load: ArcRwSignal<Load>,
    pub query: ArcRwSignal<String>,
    pub open: ArcRwSignal<Option<Open>>,
    /// Being ticked off now.
    pub ticking: ArcRwSignal<HashSet<String>>,
}

thread_local! {
    static BOARD: RefCell<Option<Board>> = const { RefCell::new(None) };
}

impl Board {
    /// The board of the open Aktion, for a page that shows some of it. It goes when the last of these pages is left.
    pub fn here(core: Core, ui: Ui) -> Board {
        on_cleanup(move || {
            if !matches!(ui.place.get_untracked(), Some(Place::Meldungen | Place::MeldungenBereich | Place::Meldung(_) | Place::MeldungLog(_))) {
                BOARD.take();
            }
        });
        let whose = core.peek_remote(|r| (r.person.clone(), r.aktion.clone())).unwrap_or_default();
        if let Some(there) = BOARD.with_borrow(|b| b.clone().filter(|b| b.whose == whose)) {
            return there;
        }
        let board = Board {
            whose,
            list: ArcRwSignal::new(Vec::new()),
            filter: ArcRwSignal::default(),
            turn: ArcRwSignal::default(),
            any: ArcRwSignal::new(false),
            next: ArcRwSignal::new(None),
            load: ArcRwSignal::new(Load::Looking),
            query: ArcRwSignal::new(String::new()),
            open: ArcRwSignal::new(None),
            ticking: ArcRwSignal::new(HashSet::new()),
        };
        BOARD.set(Some(board.clone()));
        board.look();
        board
    }

    /// Show only what `filter` lets through, from the start.
    pub fn only(&self, filter: Filter) {
        if self.filter.get_untracked() != filter {
            self.filter.set(filter);
            self.turn.update(|n| *n += 1);
            self.list.set(Vec::new());
            self.next.set(None);
            self.look();
        }
    }

    /// The next page of the list: the first one, or what is older than all that is here.
    pub fn look(&self) {
        let board = self.clone();
        board.load.set(Load::Looking);
        spawn_local(async move {
            let (turn, filter, before) = (board.turn.get_untracked(), board.filter.get_untracked(), board.next.get_untracked());
            let answer = meldung::page(&board.whose.1, filter, before.as_deref()).await;
            if board.turn.get_untracked() != turn {
                return; // something else is wanted by now
            }
            match answer {
                Ok((more, next)) => {
                    if !more.is_empty() {
                        board.any.set(true);
                    }
                    board.list.update(|l| more.into_iter().for_each(|m| put(l, m)));
                    board.next.set(next);
                    board.load.set(Load::Here);
                }
                Err(_) => board.load.set(Load::Failed),
            }
        });
    }

    pub fn ask(&self, id: String) {
        self.open.set(Some(Open { id: id.clone(), got: None, log: false }));
        let board = self.clone();
        spawn_local(async move {
            let got = meldung::one(&id).await;
            match &got {
                Ok(Whole { meldung: m, .. }) => board.list.update(|l| l.iter_mut().filter(|x| x.id == id).for_each(|x| x.clone_from(m))),
                Err(Not::There) => board.list.update(|l| l.retain(|x| x.id != id)),
                Err(Not::Reached) => {}
            }
            // (another one may have been opened since)
            if board.open.with_untracked(|o| o.as_ref().is_some_and(|o| o.id == id)) {
                board.open.update(|o| o.iter_mut().for_each(|o| o.got = Some(got.clone())));
            }
        });
    }

    /// The page of one: ask for it, unless it is the one that is open.
    pub fn ensure(&self, id: String) {
        if self.open.with_untracked(|o| o.as_ref().is_none_or(|o| o.id != id)) {
            self.ask(id);
        }
    }

    /// Tick one off, or open it again. The person may read on or leave before the server answers.
    pub fn tick(&self, ui: Ui, id: String, done: bool) {
        if !self.ticking.try_update(|t| t.insert(id.clone())).unwrap_or_default() {
            return;
        }
        // what went wrong last time is over
        ui.snack.set(None);
        let whose = self.whose.clone();
        spawn_local(async move {
            let answer = meldung::set_done(&id, done).await;
            // the list as it is now: it may have been closed and opened again
            if let Some(board) = BOARD.with_borrow(|b| b.clone().filter(|b| b.whose == whose)) {
                board.ticked(&id, &answer);
            }
            if answer == Err(Not::Reached) {
                ui.say(t().meldung_nicht_geaendert());
            }
        });
    }

    fn ticked(&self, id: &str, answer: &Result<Reported, Not>) {
        self.ticking.update(|t| {
            t.remove(id);
        });
        match answer {
            Ok(m) => self.list.update(|l| l.iter_mut().filter(|x| x.id == m.id).for_each(|x| x.clone_from(m))),
            Err(Not::There) => self.list.update(|l| l.retain(|x| x.id != id)),
            Err(Not::Reached) => return,
        }
        if self.open.with_untracked(|o| o.as_ref().is_some_and(|o| o.id == id)) {
            self.open.update(|o| {
                let Some(open) = o else { return };
                match (answer, &mut open.got) {
                    (Ok(m), Some(Ok(there))) => there.meldung.clone_from(m),
                    (Err(why), got) => *got = Some(Err(*why)),
                    _ => {}
                }
            });
        }
    }
}

/// Take one into the list, the newest first. One that is there already is replaced: ticked off between two pages, it comes on both.
fn put(list: &mut Vec<Reported>, m: Reported) {
    list.retain(|x| x.id != m.id);
    let at = list.partition_point(|x| (x.at, &x.id) > (m.at, &m.id));
    list.insert(at, m);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::meldung::Art;

    fn reported(id: &str, at: u64, done_at: Option<u64>) -> Reported {
        Reported {
            id: id.into(),
            at,
            written_at: at,
            art: Art::Fehler,
            text: String::new(),
            version: String::new(),
            geraet: String::new(),
            done_at,
            bereich: None,
            schwer: false,
        }
    }

    #[test]
    fn the_list_is_newest_first_and_holds_each_once() {
        let mut list = Vec::new();
        // as the server gives them: the open ones first, then the done ones, and one that was ticked off between two pages
        for m in [reported("b", 2, None), reported("a", 1, None), reported("d", 4, Some(9)), reported("c", 4, Some(9)), reported("b", 2, Some(9))] {
            put(&mut list, m);
        }
        assert_eq!(list.iter().map(|m| (m.id.as_str(), m.done_at)).collect::<Vec<_>>(), [("d", Some(9)), ("c", Some(9)), ("b", Some(9)), ("a", None)]);
    }
}
