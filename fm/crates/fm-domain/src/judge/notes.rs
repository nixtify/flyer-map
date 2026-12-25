//! Notes: a flag and/or a short text on a house, a street piece or a whole Gebiet, or a Sondermarker. One note is
//! one register, won by the newest stamp; deleting is an edit like any other.
use super::{sheet, validate, Judged, J};
use crate::{
    answer::Reason,
    command::NoteIn,
    event::Event,
    model::Notiz,
    note::{clean_pin, clean_text, is_note_key},
    rights::Ctx,
    state::Sheets,
    world::World,
};
use fm_rights::Action;

pub(super) fn run(world: &World, sheets: &impl Sheets, cx: &Ctx, input: &NoteIn) -> J<Judged> {
    validate::id(input.id.as_str())?;
    if !is_note_key(input.key.as_str()) {
        return Err(Reason::BadKey.into());
    }
    // a note on a whole Gebiet is a note on the Gebiet it is in
    if input.key.as_str().strip_prefix("a:").is_some_and(|area| area != input.blatt.gebiet.as_str()) {
        return Err(Reason::BadKey.into());
    }
    validate::stamp(&input.rev, cx.now, cx.limits)?;
    let text = clean_text(&input.text);
    let pin = match &input.pin {
        // (what is deleted has nothing left to say)
        Some(pin) if !input.deleted => Some(clean_pin(pin, input.key.as_str(), &text)?),
        _ => None,
    };
    if !input.deleted && input.flag.is_none() && pin.is_none() && text.is_empty() {
        return Err(Reason::BadText.into());
    }
    let (held, resource) = cx.sheet(world, &input.blatt)?;
    if held.deleted {
        return Err(Reason::Deleted.into());
    }
    cx.require(Action::Annotate, &resource)?;
    if !cx.in_time(&input.rev) {
        return Err(Reason::RunEnded.into());
    }
    let stored = sheet(sheets, &input.blatt)?;
    match stored.notes.get(&input.id) {
        // a note stays what it was made as: on its key, a Sondermarker or not
        Some(note) if note.key != input.key || (!input.deleted && note.pin.is_some() != pin.is_some()) => return Err(Reason::Exists.into()),
        Some(note) if note.rev >= input.rev => return Ok(Judged::unchanged()),
        Some(_) => {}
        None => {
            if stored.notes.len() as u32 >= cx.limits.max_notes_per_gebiet {
                return Err(Reason::LimitReached { limit: cx.limits.max_notes_per_gebiet }.into());
            }
        }
    }
    // a new point is in its Gebiet; one that is there stays when the outline is drawn anew
    let before = stored.notes.get(&input.id).and_then(|n| n.pin.as_ref()?.punkt);
    if let Some(punkt) = pin.as_ref().and_then(|p| p.punkt).filter(|p| Some(*p) != before) {
        if !fm_area::holds(&held.value.ring, punkt.at()) {
            return Err(Reason::BadValue.into());
        }
    }
    let (flag, text, pin) = if input.deleted { (None, String::new(), None) } else { (input.flag, text, pin) };
    let note = Notiz {
        id: input.id.clone(),
        key: input.key.clone(),
        blatt: input.blatt.clone(),
        flag,
        text,
        rev: input.rev.clone(),
        deleted: input.deleted,
        by: cx.principal.to_string(),
        pin,
    };
    Ok(Judged::one(Event::NoteSet { note }))
}
