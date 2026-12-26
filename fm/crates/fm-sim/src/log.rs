//! In which Lauf the server put each mark: read in its log, for the phone need not know, and once a Lauf is thrown away nothing else tells.
use crate::Sim;
use fm_aktion::log_key;
use fm_domain::{BlattId, Entry, Event, Geltung, Key, LaufId, OpId, Sheet};

/// A row of the log, as far as it is read here.
#[derive(serde::Deserialize)]
struct Beat {
    no: u64,
    entries: Vec<Entry>,
}

impl Sim {
    /// Read what was stored since the last time.
    pub(crate) fn read_log(&mut self) {
        while let Some(beat) = self.beat_after(self.beat) {
            self.beat = beat.no;
            for entry in beat.entries {
                if let Event::MarkSet { blatt, key, op, lauf, .. } = entry.event {
                    self.counted.entry((blatt, key)).or_default().insert(op, lauf);
                }
            }
        }
    }

    fn beat_after(&mut self, no: u64) -> Option<Beat> {
        let row = log_key((no + 1) % self.config.ring);
        let beat: Beat = serde_json::from_slice(self.server.journal_mut().blocks.get(&row)?).expect("a beat of the log");
        (beat.no == no + 1).then_some(beat)
    }

    /// Is this mark gone with a Lauf that was thrown away, on purpose? Either the server had put it in that Lauf, or it never took effect because a newer
    /// one of the same Lauf was there already.
    pub(crate) fn went_with_its_lauf(&self, sheet: &Sheet, blatt: &BlattId, key: &Key, op: &OpId) -> bool {
        let gone = |lauf: &Option<LaufId>| lauf.as_ref().is_some_and(|lauf| matches!(sheet.geltung.get(lauf), Some(Geltung::Weg { .. })));
        let Some(marks) = self.counted.get(&(blatt.clone(), key.clone())) else { return false };
        marks.get(op).map_or_else(|| marks.range(op..).any(|(_, lauf)| gone(lauf)), gone)
    }
}
