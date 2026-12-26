//! What a device keeps across restarts, in two pieces with different urgency. The outbox is written at once whenever it changes: an edit the
//! person has seen take effect must survive the app being killed. The base is written now and then: losing some of it only means catching up
//! from a little further back.
use fm_domain::{BlattId, Command, Key, LaufId, MarkIn, NoteId, NoteIn, OpId, Sheet, Tally, World};
use fm_rights::AccessSet;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The edits that are not confirmed yet, and the clock that stamps them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StoredOutbox {
    /// The device's clock.
    pub clock: Option<OpId>,
    /// Counts the command ids this device has given.
    pub next_cid: u64,
    /// The Lauf the person is out with: what they mark is made in it, also after the app was closed.
    #[serde(default)]
    pub lauf: Option<LaufId>,
    /// Marks gathered for the next beat: per sheet and key the newest.
    pub marks: BTreeMap<BlattId, BTreeMap<Key, MarkIn>>,
    /// Notes gathered for the next beat: per note the newest.
    pub notes: BTreeMap<NoteId, NoteIn>,
    /// Commands waiting for the next beat, in the order they were given; before each the marks and notes made until then.
    pub queue: Vec<Command>,
    /// Sent and not answered: sent again, under the same ids, after a reconnect.
    pub inflight: Vec<Command>,
    /// Answered with yes: laid over the copy until the copy has reached the position of the answer.
    pub settling: Vec<(u64, Command)>,
}

/// What an app keeps of what the server says. Raised when the app begins to keep more: an app of before, still running after the server was
/// updated, dropped what it did not know and wrote the rest, so a copy of a lower form is fetched anew.
pub const FORM: u32 = 6;

/// The confirmed copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StoredBase {
    /// What is held is known not to be what the person may see now (their rights or the Gebiete changed): a snapshot is needed before
    /// anything else. Kept with the copy, so that an app killed before the snapshot came still knows.
    #[serde(default)]
    pub stale: bool,
    /// By which rules of sight the server chose what is in it ([`fm_protocol::SIGHT`]).
    #[serde(default)]
    pub sight: u32,
    /// By which app it was written ([`FORM`]).
    #[serde(default)]
    pub form: u32,
    /// The rights the server cut it by, as they held then.
    #[serde(default)]
    pub access: AccessSet,
    pub cursor: u64,
    pub world: World,
    pub sheets: BTreeMap<BlattId, Sheet>,
    /// Those of the sheets that were cut with their notes. Kept with the copy: an app killed before the notes came still knows that they are missing.
    #[serde(default)]
    pub with_notes: BTreeSet<BlattId>,
    /// Those of the sheets nobody shows any more, held on for what was done here and is not confirmed (`Device::close`). Kept with the copy: an app
    /// killed meanwhile still lets them go.
    #[serde(default)]
    pub leaving: BTreeSet<BlattId>,
    pub tallies: BTreeMap<BlattId, Tally>,
}

/// The copy as it is written, without its own copy of what is in it.
#[derive(Serialize)]
struct Written<'a> {
    stale: bool,
    sight: u32,
    form: u32,
    access: &'a AccessSet,
    cursor: u64,
    world: &'a World,
    sheets: BTreeMap<&'a BlattId, &'a Sheet>,
    with_notes: BTreeSet<&'a BlattId>,
    leaving: &'a BTreeSet<BlattId>,
    tallies: &'a BTreeMap<BlattId, Tally>,
}

impl StoredBase {
    /// To be written: the copy with only those of its sheets that `keeps` names. What is only looked at in passing is fetched again.
    pub fn keeping(&self, keeps: impl Fn(&BlattId) -> bool) -> impl Serialize + '_ {
        let StoredBase { stale, sight, form, access, cursor, world, sheets, with_notes, leaving, tallies } = self;
        Written {
            stale: *stale,
            sight: *sight,
            form: *form,
            access,
            cursor: *cursor,
            world,
            sheets: sheets.iter().filter(|(b, _)| keeps(b)).collect(),
            with_notes: with_notes.iter().filter(|b| keeps(b)).collect(),
            leaving,
            tallies,
        }
    }
}

/// At most this many answered edits are held back for a stored copy that does not catch up (a device that cannot write its copy at all).
pub const HOLD_MAX: usize = 1000;

impl StoredOutbox {
    /// How many edits the server has not answered.
    pub fn waiting(&self) -> usize {
        self.marks.values().map(BTreeMap::len).sum::<usize>() + self.notes.len() + self.queue.len() + self.inflight.len()
    }

    /// What to store of the outbox while the stored copy reaches only `stored_cursor`. The device drops an edit answered with yes once its
    /// copy in memory holds it; the host may write the copy later than the outbox (a large copy is gathered, a small outbox is written at
    /// once). An edit that `stored_before` (the outbox as last stored) still held stays in it until the stored copy has reached it, so that
    /// an app killed between the two writes shows it all the same. The held ones come first: they are older than anything still settling.
    pub fn keeping(&self, stored_before: &[(u64, Command)], stored_cursor: u64) -> StoredOutbox {
        let mut held: Vec<(u64, Command)> =
            stored_before.iter().filter(|(at, c)| *at > stored_cursor && !self.settling.iter().any(|(_, k)| k.cid == c.cid)).cloned().collect();
        if held.len() > HOLD_MAX {
            held.drain(..held.len() - HOLD_MAX);
        }
        let mut out = self.clone();
        held.append(&mut out.settling);
        out.settling = held;
        out
    }
}
