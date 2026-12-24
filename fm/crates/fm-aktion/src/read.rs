//! What a device reads, cut to its caller by `decide` and by nothing else: the world it may see, a sheet, the entries it missed.
use crate::{
    aktion::{reason_of, Aktion},
    journal::{log_key, sheet_key, Journal},
    record::Beat,
};
use fm_domain::{block::Part, BlattId, Caller, Ctx, Entry, Event, Reason, World};
use fm_protocol::{Catchup, SheetPage, Snapshot, MAX_PAGE_ENTRIES, SIGHT};
use fm_rights::Action;
use std::collections::{BTreeMap, BTreeSet};

/// A sheet as it goes to a device: the stored parts, byte for byte, and the entries about it that came after they were stored. The
/// server neither reads nor rewrites the parts to send them, but for those with notes in them, to somebody who may not read these.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetBytes {
    pub blatt: BlattId,
    pub head: u64,
    pub notes: bool,
    pub parts: Vec<Vec<u8>>,
    pub tail: Vec<Entry>,
}

impl SheetBytes {
    /// The JSON of a `fm_protocol::SheetPage`, put together around the parts as they are.
    pub fn to_json(&self) -> Vec<u8> {
        let mut out = format!("{{\"gebiet\":{},\"head\":{},\"notes\":{},\"parts\":[", json(&self.blatt), self.head, self.notes).into_bytes();
        for (i, part) in self.parts.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            out.extend_from_slice(part);
        }
        out.extend_from_slice(format!("],\"tail\":{}}}", json(&self.tail)).as_bytes());
        out
    }

    /// The same as a typed page (what a device makes of [`SheetBytes::to_json`]); `None` when a part cannot be read.
    pub fn page(&self) -> Option<SheetPage> {
        let parts = self.parts.iter().map(|bytes| serde_json::from_slice::<Part>(bytes).ok()).collect::<Option<Vec<_>>>()?;
        Some(SheetPage { blatt: self.blatt.clone(), head: self.head, notes: self.notes, parts, tail: self.tail.clone() })
    }
}

/// The bytes of a stored part as they go to somebody who may not read the notes: the same ones when there are none in it (a text cannot look like this,
/// its quotes are written with a stroke before them). `None`: this is no part.
fn without_notes(bytes: Vec<u8>) -> Option<Vec<u8>> {
    const NONE: &[u8] = b"\"n\":[]";
    if bytes.windows(NONE.len()).any(|w| w == NONE) {
        return Some(bytes);
    }
    let part: Part = serde_json::from_slice(&bytes).ok()?;
    serde_json::to_vec(&Part { n: Vec::new(), ..part }).ok()
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

impl<J: Journal> Aktion<J> {
    /// The world as the caller may see it, and how far each Gebiet is that it may be told of. Of what was deleted only that is in it which a Lauf
    /// still names: where the work was done, and for which Gruppe.
    pub fn snapshot(&mut self, caller: &Caller, now: u64) -> Result<Snapshot, Reason> {
        self.settled()?;
        let cx = Ctx::new(&self.frame.org, &self.frame.aktion, caller, &self.state.world, now, &self.frame.limits);
        cx.enter()?;
        let world = &self.state.world;
        let laeufe: BTreeMap<_, _> = world.laeufe.iter().filter(|(_, l)| cx.sees_lauf(world, l)).map(|(id, l)| (id.clone(), l.clone())).collect();
        let worked: BTreeSet<_> = laeufe.values().map(|l| &l.blatt.gebiet).collect();
        // (also by a Lauf the caller does not see yet: when it ends they do, and are told nothing of the Gruppe then)
        let named: BTreeSet<_> = world.laeufe.values().filter_map(|l| l.gruppe.as_ref()).collect();
        let overview = cx.overview();
        // the same question as for the event ([`Ctx::sees`])
        let reads = |blatt: &BlattId| world.gebiete.get(&blatt.gebiet).is_some_and(|h| cx.may_in(Action::Read, &h.value, blatt));
        let seen = World {
            rahmen: world.rahmen.clone(),
            gruppen: world.gruppen.iter().filter(|(id, h)| overview && (!h.deleted || named.contains(id))).map(|(id, h)| (id.clone(), h.clone())).collect(),
            gebiete: world
                .gebiete
                .iter()
                .filter(|(id, h)| (!h.deleted || worked.contains(id)) && cx.knows(&h.value))
                .map(|(id, h)| (id.clone(), h.clone()))
                .collect(),
            laeufe,
            fertig: world.fertig.iter().filter(|(blatt, _)| reads(blatt)).map(|(blatt, fertig)| (blatt.clone(), fertig.clone())).collect(),
        };
        let blaetter = seen.gebiete.values().flat_map(|h| h.value.blaetter()).map(|(_, blatt)| blatt);
        let tallies: BTreeMap<_, _> = blaetter.filter(|blatt| cx.sees_progress(world, blatt)).map(|blatt| (blatt.clone(), self.state.tally(&blatt))).collect();
        Ok(Snapshot {
            head: self.state.head,
            floor: self.state.floor,
            server_now: now,
            world: seen,
            tallies,
            sight: SIGHT,
            access: Some(caller.access.clone()),
        })
    }

    /// A sheet the caller may read (also of a deleted Gebiet: its orphans are what a clean-up shows).
    pub fn sheet(&mut self, caller: &Caller, blatt: &BlattId, now: u64) -> Result<SheetBytes, Reason> {
        self.settled()?;
        let cx = Ctx::new(&self.frame.org, &self.frame.aktion, caller, &self.state.world, now, &self.frame.limits);
        cx.enter()?;
        let (held, resource) = cx.sheet(&self.state.world, blatt)?;
        cx.require(Action::Read, &resource)?;
        let notes = cx.reads_notes(&held.value, blatt);
        let mut parts = Vec::new();
        for part in 0..self.state.parts.get(blatt).copied().unwrap_or(0) {
            if let Some(bytes) = self.journal.get(&sheet_key(blatt, part)).map_err(|f| reason_of(&f))? {
                parts.push(if notes { bytes } else { without_notes(bytes).ok_or(Reason::Storage)? });
            }
        }
        let tail = self.state.tail.iter().filter(|e| e.event.sheet() == Some(blatt) && (notes || !matches!(e.event, Event::NoteSet { .. }))).cloned().collect();
        Ok(SheetBytes { blatt: blatt.clone(), head: self.state.head, notes, parts, tail })
    }

    /// The entries after position `since` that the caller may see, at most `limit` of them.
    pub fn catchup(&mut self, caller: &Caller, since: u64, limit: u32, now: u64) -> Result<Catchup, Reason> {
        self.settled()?;
        let cx = Ctx::new(&self.frame.org, &self.frame.aktion, caller, &self.state.world, now, &self.frame.limits);
        cx.enter()?;
        let (head, floor) = (self.state.head, self.state.floor);
        let resync = Catchup::Resync { head, floor };
        if since > head || since < floor {
            return Ok(resync);
        }
        let limit = limit.clamp(1, MAX_PAGE_ENTRIES) as usize;
        let (mut entries, mut next, mut full) = (Vec::new(), since, false);
        let mut lost = false;
        let mut look = |entry: &Entry, entries: &mut Vec<Entry>| {
            if entry.seq <= next || full {
                return;
            }
            if entries.len() == limit {
                full = true;
                return;
            }
            next = entry.seq;
            // a Lauf that let the caller in ended, or goes on: with it went, or came, all there is to see of its Gebiet
            lost |= cx.comes_or_goes(caller, &self.state.world, &entry.event);
            if cx.sees(&self.state.world, &entry.event) {
                entries.push(entry.clone());
            } else {
                // it may be gone from the caller's sight with this very change: what the device holds of it must go
                lost |= cx.loses(&entry.event);
            }
        };
        // the beats the saved world includes are read from the log; the ones after it are held
        let (saved_beat, saved_head) = self.state.saved;
        if since < saved_head {
            let stored: Vec<u64> = self.state.index.iter().filter(|(no, last)| *last > since && *no <= saved_beat).map(|(no, _)| *no).collect();
            for no in stored {
                let bytes = self.journal.get(&log_key(no % self.config.ring)).map_err(|f| reason_of(&f))?;
                let Some(beat) = bytes.and_then(|b| serde_json::from_slice::<Beat>(&b).ok()).filter(|beat| beat.no == no) else { return Ok(resync) };
                beat.entries.iter().for_each(|e| look(e, &mut entries));
            }
        }
        self.state.tail.iter().for_each(|e| look(e, &mut entries));
        if lost {
            return Ok(resync);
        }
        Ok(Catchup::Entries { entries, next, head, more: next < head })
    }
}
