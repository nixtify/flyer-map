//! The answers the server remembers, so that a command sent again (its answer was lost with the connection) gets the same one and happens once. A device
//! sends again only what it has no answer to: what it sent last, and what it has sent again since. So it is each device's last beats that are kept,
//! however much the others have sent since (a phone can be hours in a cellar), and an answer that was asked for again counts as new: at the end of a
//! tunnel every connection may last just long enough to send. (The app takes a new name each time it is started: "a device" is one run of it.)
use crate::record::Ack;
use std::collections::{BTreeMap, VecDeque};

/// Of so many beats of a device the answers are kept. It sends on every beat, also before the answer to the last one is there; what is not answered
/// after 20 seconds it sends again.
const BEATS: usize = 6;

#[derive(Debug, Default)]
pub(crate) struct Acks {
    /// Per device, oldest first.
    devices: BTreeMap<(String, String), VecDeque<Ack>>,
    len: usize,
}

/// The person and the device: a command id is the name of the device and a number (`fm_client`).
fn device(by: &str, cid: &str) -> (String, String) {
    (by.to_string(), cid.rsplit_once('-').map_or(cid, |(name, _)| name).to_string())
}

impl Acks {
    pub fn get(&self, by: &str, cid: &str) -> Option<&Ack> {
        self.devices.get(&device(by, cid))?.iter().rev().find(|ack| ack.cid.as_str() == cid)
    }

    /// Remember this answer, as the device's newest if it was there already, and forget what is no longer needed: at most `kept` in all, those of the
    /// devices that have been quiet longest first.
    pub fn add(&mut self, ack: Ack, kept: usize) {
        let own = self.devices.entry(device(&ack.by, ack.cid.as_str())).or_default();
        if let Some(at) = own.iter().rposition(|known| known.cid == ack.cid) {
            own.remove(at);
            self.len -= 1;
        }
        own.push_back(ack);
        self.len += 1;
        let beats = own.iter().zip(own.iter().skip(1)).filter(|(a, b)| a.beat != b.beat).count() + 1;
        if beats > BEATS {
            let oldest = own[0].beat;
            while own.front().is_some_and(|ack| ack.beat == oldest) {
                own.pop_front();
                self.len -= 1;
            }
        }
        while self.len > kept {
            let quietest = self.devices.iter().min_by_key(|(_, own)| own.back().map(|ack| ack.beat)).map(|(name, _)| name.clone());
            let Some(name) = quietest else { break };
            if let Some(own) = self.devices.get_mut(&name) {
                own.pop_front();
                self.len -= 1;
                if own.is_empty() {
                    self.devices.remove(&name);
                }
            }
        }
    }

    /// All of them, for the storage.
    pub fn all(&self) -> Vec<Ack> {
        self.devices.values().flatten().cloned().collect()
    }
}
