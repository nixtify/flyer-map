//! A half filled page that leads on to another one, and is come back to.
use super::state::{Place, Ui};
use leptos::prelude::*;

/// What was typed on a page and not saved, while another one that it leads to is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub name: String,
    pub color: u8,
}

impl Ui {
    /// On to `next` from a half filled page, which keeps what was typed (`resume`) as long as the way back is there.
    pub fn show_keeping(self, next: Place, draft: Draft) {
        self.draft.set_value(self.place.get_untracked().map(|now| (now, draft)));
        self.show(next);
    }

    /// What was typed on this page before it led on. Once: whoever leaves it after that has given it up.
    pub fn resume(self, place: &Place) -> Option<Draft> {
        self.draft.try_update_value(Option::take).flatten().filter(|(at, _)| at == place).map(|(_, draft)| draft)
    }
}
