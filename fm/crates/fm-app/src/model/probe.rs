//! For tests: the device of a person of the try-out Aktion, as it stands after it has loaded.
use fm_client::{Config, Device};
use fm_domain::{Caller, LaufId};
use fm_local::{frame, Local, Persona};
use fm_protocol::Snapshot;
use fm_rights::{AccessSet, Grant, Role, Scope};
use std::sync::OnceLock;

pub const NOW: u64 = 1_800_000_000_000;

pub fn device(persona: Persona) -> Device {
    // furnishing the town takes a second: once for each person
    static KEPT: [OnceLock<(Caller, Snapshot)>; Persona::ALL.len()] = [const { OnceLock::new() }; Persona::ALL.len()];
    let at = Persona::ALL.iter().position(|p| *p == persona).expect("all of them");
    let (me, snapshot) = KEPT[at].get_or_init(|| {
        let mut local = Local::new(persona, NOW);
        let snapshot = local.snapshot(NOW).expect("everybody of the try-out may come in");
        (local.me().clone(), snapshot)
    });
    let mut device = Device::new(frame(), me.clone(), "dev", Config::default(), None, None, NOW);
    device.got_snapshot(snapshot.clone(), NOW);
    device
}

/// The device of a guest of one Lauf, before it has loaded anything.
pub fn guest() -> Device {
    let f = frame();
    let grant = Grant::new(Role::Guest, Scope::Lauf { org: f.org.clone(), aktion: f.aktion.clone(), lauf: LaufId::new("l") });
    Device::new(f, Caller::new("gast", AccessSet::new(vec![grant])), "dev", Config::default(), None, None, NOW)
}
