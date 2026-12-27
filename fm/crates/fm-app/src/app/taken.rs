//! The Gebiet the person works in is taken from under their hands: somebody deleted it, gave it to another Gruppe, or the person's own right to it
//! ended. The bench goes with it, and they are told why: what they would tap from then on is refused.
use super::{actions, state::Ui};
use crate::{core::Core, text::t};
use fm_domain::{Action, BlattId, GebietId};
use leptos::prelude::*;

/// How it is with the Gebiet the person works in.
#[derive(Clone, Debug, PartialEq)]
enum Stand {
    /// Drawn on this device; the server has not said yet that it is there.
    Drawn,
    Here,
    /// The server said no to it: that is said already, with the reason.
    Refused,
    /// It is there no more.
    Gone,
    /// It is, and is not the person's to see into any more.
    Closed(String),
    /// Nothing of the Aktion is theirs any more: that is said already ([`crate::core::Heard::Shut`]).
    Shut,
}

/// `named`: what it is called, if it is there; `known`: does the server have it; `before`: how it was.
fn stand(before: Option<&Stand>, named: Option<&str>, known: bool, readable: bool) -> Stand {
    match (named, before) {
        (None, Some(Stand::Drawn | Stand::Refused)) => Stand::Refused,
        (None, _) => Stand::Gone,
        (Some(name), _) if !readable => Stand::Closed(name.into()),
        (Some(_), _) if known => Stand::Here,
        (Some(_), _) => Stand::Drawn,
    }
}

fn look(core: Core, gebiet: &GebietId, before: Option<&Stand>) -> Option<Stand> {
    core.read(|i| {
        let device = &i.device;
        let readable = device.may(Action::Read, gebiet, crate::core::now());
        // (an app that only is too old is shut as well, and what is marked in it goes out after the update)
        if device.is_shut() && !readable {
            return Stand::Shut;
        }
        // (a snapshot from before the Gebiet, or before the server's word on it: the device still waits to hear of it; one that is
        // deleted stays known as such)
        if !device.world().gebiete.contains_key(gebiet) && device.opened().contains(&BlattId::own(gebiet)) {
            return before.cloned().unwrap_or(Stand::Drawn);
        }
        let named = device.world().gebiet(gebiet).map(|g| g.name.as_str());
        stand(before, named, device.base().world.gebiet(gebiet).is_some(), readable)
    })
}

pub fn watch(core: Core, ui: Ui) {
    let now = Memo::new(move |before: Option<&Option<(GebietId, Stand)>>| {
        let gebiet = ui.working.get()?;
        let before = before.and_then(Option::as_ref).filter(|(g, _)| *g == gebiet).map(|(_, stand)| stand);
        let stand = look(core, &gebiet, before)?;
        Some((gebiet, stand))
    });
    Effect::new(move |_| {
        let Some((_, stand)) = now.get() else { return };
        if matches!(stand, Stand::Drawn | Stand::Here) {
            return;
        }
        actions::stop_working(core, ui);
        match stand {
            Stand::Gone => ui.tell(t().gebiete_weg_geloescht()),
            Stand::Closed(name) => ui.tell(t().gebiete_weg_vergeben(name)),
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gebiet_the_server_never_had_was_not_deleted() {
        let drawn = stand(None, Some("Hafen"), false, true);
        assert_eq!(drawn, Stand::Drawn);
        assert_eq!(stand(Some(&drawn), None, false, false), Stand::Refused);
        let here = stand(Some(&drawn), Some("Hafen"), true, true);
        assert_eq!((stand(Some(&here), None, false, false), here), (Stand::Gone, Stand::Here));
    }

    #[test]
    fn one_given_away_is_named() {
        assert_eq!(stand(Some(&Stand::Here), Some("Hafen"), true, false), Stand::Closed("Hafen".into()));
    }
}
