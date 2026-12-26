//! What a map of many Gebiete asks of the device: which sheets moved, and how far each is, without a copy of any.
mod rig;

use fm_client::Device;
use fm_domain::{Key, Status};
use fm_testkit::*;
use rig::{Rig, PACE};

/// How far it is, counted the long way: from the sheet with everything pending laid over it.
fn counted(device: &Device, gebiet: &str) -> Option<fm_domain::Tally> {
    device.sheet(&blatt(gebiet)).map(|s| s.tally())
}

#[test]
fn only_the_sheet_a_mark_is_in_moves_and_the_count_follows() {
    let mut rig = Rig::live(admin());
    assert!(!rig.device.holds_sheet(&blatt("a1")));
    rig.open("a1");
    rig.open("a2");
    assert!(rig.device.holds_sheet(&blatt("a1")) && rig.device.holds_sheet(&blatt("a2")));
    let turns = |rig: &Rig| (rig.device.turn(&blatt("a1")), rig.device.turn(&blatt("a2")));
    let mark = |rig: &mut Rig, houses: &[usize], status: Status| {
        let keys: Vec<Key> = houses.iter().map(|n| house(*n)).collect();
        let before = turns(rig);
        let dos = rig.device.mark(&blatt("a1"), &keys, status, rig.now).expect("may mark");
        let after = turns(rig);
        assert!(after.0 != before.0 && after.1 == before.1, "a1 moved and a2 did not");
        assert_eq!(rig.device.known_tally(&blatt("a1")), counted(&rig.device, "a1"));
        rig.run(dos);
        rig.now += 1;
    };
    mark(&mut rig, &[1, 2, 3], Status::Completed);
    // stored: what was pending is in the sheet now, and what is pending next lies over it
    rig.tick(PACE);
    rig.beat();
    assert_eq!(rig.device.known_tally(&blatt("a1")).map(|t| t.houses[Status::Completed.index()]), Some(3));
    mark(&mut rig, &[2, 4], Status::Later);
    let houses = rig.device.known_tally(&blatt("a1")).expect("held").houses;
    assert_eq!((houses[Status::Completed.index()], houses[Status::Later.index()]), (2, 2));
}

#[test]
fn a_tick_in_which_nothing_happens_moves_nothing_and_closing_does() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    let before = rig.device.turn(&blatt("a1"));
    rig.tick(PACE);
    assert_eq!(rig.device.turn(&blatt("a1")), before);
    let dos = rig.device.close(&blatt("a1"));
    rig.run(dos);
    assert!(rig.device.turn(&blatt("a1")) != before && !rig.device.holds_sheet(&blatt("a1")));
}

#[test]
fn the_written_copy_is_the_copy_without_what_is_only_looked_at() {
    let mut rig = Rig::live(admin());
    rig.open("a1");
    rig.open("a2");
    let dos = rig.device.note(None, &blatt("a1"), &house(1), None, "Tor", None, false, rig.now).expect("may write").1;
    rig.run(dos);
    // (waiting it is among the notes already, and stored as well)
    let texts = |rig: &Rig| rig.device.notes(&blatt("a1")).map(|notes| notes.values().map(|n| n.text.clone()).collect::<Vec<_>>());
    assert_eq!(texts(&rig), Some(vec!["Tor".to_string()]));
    rig.tick(PACE);
    rig.beat();
    assert_eq!(texts(&rig), Some(vec!["Tor".to_string()]));
    assert_eq!(rig.device.notes(&blatt("b1")), None);

    // (left with a mark that is still on its way)
    rig.mark("a1", 1, Status::Completed);
    let dos = rig.device.close(&blatt("a1"));
    rig.run(dos);
    let base = rig.device.base();
    assert!(base.leaving.contains(&blatt("a1")));
    let read = |keeps: fn(&fm_domain::BlattId) -> bool| -> fm_client::StoredBase {
        let text = serde_json::to_string(&base.keeping(keeps)).expect("written");
        serde_json::from_str(&text).expect("read again")
    };
    assert_eq!(read(|_| true), *base);
    let mut without = base.clone();
    without.sheets.remove(&blatt("a2"));
    without.with_notes.remove(&blatt("a2"));
    assert_eq!(read(|b| *b == blatt("a1")), without);
}
