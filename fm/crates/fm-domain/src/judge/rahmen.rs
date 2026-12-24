//! The time window of the Aktion and its tasks: started, closed and switched off on their own, by who runs the Aktion.
use super::{lauf, Judged};
use crate::{answer::Reason, command::RahmenIn, event::Event, rahmen::Rahmen, rights::Ctx, world::World};
use fm_rights::{Action, Aufgabe};

/// A task that no longer runs has no Lauf running either: they end with it.
pub(super) fn set(world: &World, cx: &Ctx, input: &RahmenIn) -> Result<Judged, Reason> {
    cx.require(Action::ManageAktion, &cx.aktion_resource())?;
    let old = &world.rahmen;
    if old.rev != input.base_rev {
        return Err(Reason::RevMismatch { current: old.rev });
    }
    if matches!((input.von, input.bis), (Some(von), Some(bis)) if von >= bis) {
        return Err(Reason::BadValue);
    }
    let rahmen = Rahmen {
        von: input.von,
        bis: input.bis,
        verteilen: old.verteilen.to(input.verteilen, cx.now),
        einsammeln: old.einsammeln.to(input.einsammeln, cx.now),
        rev: old.rev,
    };
    if rahmen == *old {
        return Ok(Judged::unchanged());
    }
    let closed: Vec<Aufgabe> = Aufgabe::ALL.into_iter().filter(|a| old.runs(*a) && !rahmen.runs(*a)).collect();
    let mut judged = Judged::one(Event::RahmenSet { rahmen: Rahmen { rev: old.rev + 1, ..rahmen } });
    judged.events.extend(lauf::end_all(world, cx, &closed));
    Ok(judged)
}
