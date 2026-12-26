//! What the server of an Aktion holds in memory, and how it comes from the storage and goes back to it: the saved world, then the beats that came
//! after it; the sheets of the Gebiete in use, loaded when first needed and written back in the parts that changed.
use crate::{
    acks::Acks,
    journal::{log_key, sheet_key, Fault, Journal, WORLD},
    record::{Beat, Record, VERSION},
    Config,
};
use fm_domain::{
    apply_event,
    block::{cut, part_of_key, part_of_note, Part},
    clock::{decode_clock, encode_clock, ClockState},
    judge::SERVER,
    BlattId, Entry, Event, Frame, Sheet, Sheets, Tally, World,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    Storage(Fault),
    /// The storage holds another Aktion (or another Organisation).
    Foreign,
    /// The storage was written by a layout this server does not know, or is damaged.
    Unreadable,
}

impl From<Fault> for OpenError {
    fn from(fault: Fault) -> OpenError {
        OpenError::Storage(fault)
    }
}

/// A sheet in memory and which of its parts differ from the storage.
#[derive(Debug, Default)]
pub(crate) struct Loaded {
    pub sheet: Sheet,
    pub dirty: BTreeSet<u32>,
    /// Touched since the last save: a sheet nobody touched between two saves is let go.
    pub used: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Held(pub BTreeMap<BlattId, Loaded>);

impl Sheets for Held {
    fn get(&self, blatt: &BlattId) -> Option<&Sheet> {
        self.0.get(blatt).map(|l| &l.sheet)
    }
    fn get_mut(&mut self, blatt: &BlattId) -> Option<&mut Sheet> {
        self.0.get_mut(blatt).map(|l| &mut l.sheet)
    }
}

pub(crate) struct State {
    pub world: World,
    pub clock: ClockState,
    /// The position of the newest stored entry.
    pub head: u64,
    /// The number of the newest stored beat.
    pub beat: u64,
    /// The beat and position the saved world includes.
    pub saved: (u64, u64),
    pub floor: u64,
    pub index: VecDeque<(u64, u64)>,
    pub acks: Acks,
    pub sheets: Held,
    /// How far every sheet with marks is, as of the newest stored beat.
    pub tallies: BTreeMap<BlattId, Tally>,
    pub parts: BTreeMap<BlattId, u32>,
    /// The stored entries the saved world does not include yet.
    pub tail: Vec<Entry>,
    /// What was read is of an older form and was brought up to date. It is saved with the next beat: read again under the beats that follow, the old
    /// form could mean something else.
    pub old: bool,
}

fn unreadable<T>(_: T) -> OpenError {
    OpenError::Unreadable
}

impl State {
    fn fresh() -> State {
        State {
            world: World::default(),
            clock: ClockState { wall: 0, counter: 0, node: SERVER.into() },
            head: 0,
            beat: 0,
            saved: (0, 0),
            floor: 0,
            index: VecDeque::new(),
            acks: Acks::default(),
            sheets: Held::default(),
            tallies: BTreeMap::new(),
            parts: BTreeMap::new(),
            tail: Vec::new(),
            old: false,
        }
    }

    /// Read the saved world and apply the beats stored after it.
    pub fn load<J: Journal>(journal: &mut J, frame: &Frame, config: &Config) -> Result<State, OpenError> {
        let mut state = State::fresh();
        if let Some(bytes) = journal.get(WORLD)? {
            let record: Record = serde_json::from_slice(&bytes).map_err(unreadable)?;
            if record.v != VERSION {
                return Err(OpenError::Unreadable);
            }
            if record.org != frame.org || record.aktion != frame.aktion {
                return Err(OpenError::Foreign);
            }
            state.world = record.world;
            state.clock = decode_clock(record.clock.as_str()).ok_or(OpenError::Unreadable)?;
            (state.head, state.beat, state.saved, state.floor) = (record.head, record.beat, (record.beat, record.head), record.floor);
            state.index = record.index.into();
            record.acks.into_iter().for_each(|ack| state.acks.add(ack, config.acks_kept));
            (state.tallies, state.parts) = (record.tallies, record.parts);
        }
        // the beats stored after the save, until a slot holds something else (an older round of the ring, or nothing)
        for _ in 0..config.ring {
            let no = state.beat + 1;
            let Some(bytes) = journal.get(&log_key(no % config.ring))? else { break };
            let beat: Beat = serde_json::from_slice(&bytes).map_err(unreadable)?;
            if beat.no != no {
                break;
            }
            for entry in &beat.entries {
                if let Some(blatt) = entry.event.sheet() {
                    state.need(journal, blatt)?;
                }
            }
            state.take(beat, config);
        }
        let tail = std::mem::take(&mut state.tail);
        state.count(&tail);
        state.old = state.world.bring_up_to_date();
        Ok(State { tail, ..state })
    }

    /// Hold a sheet: as it is stored, or empty when nothing was ever written to it.
    pub fn need<J: Journal>(&mut self, journal: &mut J, blatt: &BlattId) -> Result<(), Fault> {
        if self.sheets.0.contains_key(blatt) {
            return Ok(());
        }
        let mut sheet = Sheet::default();
        for part in 0..self.parts.get(blatt).copied().unwrap_or(0) {
            let Some(bytes) = journal.get(&sheet_key(blatt, part))? else { continue };
            let readable = serde_json::from_slice::<Part>(&bytes).is_ok_and(|block| block.lay_over(&mut sheet));
            if !readable {
                return Err(Fault::Failed("a stored sheet part cannot be read".into()));
            }
        }
        self.sheets.0.insert(blatt.clone(), Loaded { sheet, ..Loaded::default() });
        Ok(())
    }

    /// Note which stored parts an event makes stale.
    pub fn touch(&mut self, event: &Event) {
        let Some(blatt) = event.sheet() else { return };
        let parts = self.parts.get(blatt).copied().unwrap_or(1);
        let Some(loaded) = self.sheets.0.get_mut(blatt) else { return };
        loaded.used = true;
        let (keys, notes): (&[_], &[_]) = match event {
            Event::MarkSet { key, .. } => (std::slice::from_ref(key), &[]),
            Event::MarksRemoved { keys, .. } => (keys, &[]),
            Event::NoteSet { note } => (&[], std::slice::from_ref(&note.id)),
            Event::NotesRemoved { ids, .. } => (&[], ids),
            Event::HandedOver { keys, notes, .. } => (keys, notes),
            // (the word stands in the first part; the marks as they lie in the others are read by it)
            Event::LaufGilt { .. } | Event::LaufVerworfen { .. } => {
                loaded.dirty.insert(0);
                return;
            }
            _ => (&[], &[]),
        };
        loaded.dirty.extend(keys.iter().map(|k| part_of_key(k, parts)));
        loaded.dirty.extend(notes.iter().map(|n| part_of_note(n, parts)));
    }

    /// A beat that is stored becomes part of the state. (On waking its events are applied here; in a running server they were applied when judged.)
    pub fn take(&mut self, beat: Beat, config: &Config) {
        self.take_stored(beat, config, true);
    }

    pub fn take_stored(&mut self, beat: Beat, config: &Config, apply: bool) {
        for entry in &beat.entries {
            if apply {
                apply_event(&mut self.world, &mut self.sheets, &entry.by, &entry.event);
            }
            self.touch(&entry.event);
            self.head = entry.seq;
        }
        beat.acks.into_iter().for_each(|ack| self.acks.add(ack, config.acks_kept));
        self.beat = beat.no;
        self.index.push_back((beat.no, self.head));
        // what the ring has overwritten is gone
        while self.index.front().is_some_and(|(no, _)| no + config.ring <= self.beat) {
            if let Some((_, last)) = self.index.pop_front() {
                self.floor = last;
            }
        }
        self.tail.extend(beat.entries);
    }

    /// How far a Gebiet is in one task. What the open beat did to it is not in there: it may never be stored.
    pub fn tally(&self, blatt: &BlattId) -> Tally {
        self.tallies.get(blatt).copied().unwrap_or_default()
    }

    /// Count the sheets again that these stored entries touched.
    pub fn count(&mut self, entries: &[Entry]) {
        let touched: BTreeSet<&BlattId> = entries.iter().filter_map(|e| e.event.sheet()).collect();
        for blatt in touched {
            if let Some(loaded) = self.sheets.0.get(blatt) {
                self.tallies.insert(blatt.clone(), loaded.sheet.tally());
            }
        }
    }

    /// The blocks that save the state as it is now: the world, and the parts of the sheets that changed. A sheet that has outgrown its parts is
    /// cut into more (never fewer), and then written whole.
    pub fn save_puts(&mut self, frame: &Frame, config: &Config) -> Vec<(String, Vec<u8>)> {
        let mut puts = Vec::new();
        for (blatt, loaded) in self.sheets.0.iter_mut().filter(|(_, l)| !l.dirty.is_empty()) {
            let have = self.parts.get(blatt).copied().unwrap_or(1);
            let size = loaded.sheet.layers() * config.mark_bytes + loaded.sheet.notes.len() * config.note_bytes;
            let want = (size.div_ceil(config.part_bytes.max(1)).max(1) as u32).next_power_of_two().max(have);
            let all = want != have || !self.parts.contains_key(blatt);
            self.parts.insert(blatt.clone(), want);
            for (number, part) in cut(&loaded.sheet, want, |p| all || loaded.dirty.contains(&p)) {
                puts.push((sheet_key(blatt, number), serde_json::to_vec(&part).unwrap_or_default()));
            }
        }
        let record = Record {
            v: VERSION,
            org: frame.org.clone(),
            aktion: frame.aktion.clone(),
            world: self.world.clone(),
            clock: encode_clock(&self.clock),
            head: self.head,
            beat: self.beat,
            floor: self.floor,
            index: self.index.iter().copied().collect(),
            acks: self.acks.all(),
            tallies: self.tallies.clone(),
            parts: self.parts.clone(),
        };
        puts.push((WORLD.to_string(), serde_json::to_vec(&record).unwrap_or_default()));
        puts
    }

    /// The blocks of `save_puts` are stored.
    pub fn saved(&mut self) {
        (self.saved, self.old) = ((self.beat, self.head), false);
        self.tail.clear();
        self.sheets.0.retain(|_, l| l.used);
        for loaded in self.sheets.0.values_mut() {
            loaded.dirty.clear();
            loaded.used = false;
        }
    }
}
