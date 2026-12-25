//! What must hold after any weather: every device shows what the server would show its person, and no edit they saw take effect is lost.
use fm_domain::{BlattId, Sheet, World};
use fm_sim::Sim;
use fm_testkit::*;

/// What is there: a device keeps what was deleted as a tombstone, the server does not show it.
fn live(world: &World) -> World {
    let mut world = world.clone();
    world.gruppen.retain(|_, h| !h.deleted);
    world.gebiete.retain(|_, h| !h.deleted);
    world
}

pub fn check(sim: &mut Sim, seed: u64) {
    sim.settle();
    for p in 0..sim.phones.len() {
        let who = sim.phones[p].who.clone();
        let name = format!("seed {seed}, phone {p} ({})", who.principal);
        if sim.phones[p].device.is_shut() {
            assert_eq!(who.principal, "gero", "{name}: put out for good, and not even a guest");
            continue;
        }
        let truth = live(&sim.truth(&who));
        assert_eq!(live(sim.phones[p].device.world()), truth, "{name}: the world");
        let opened: Vec<BlattId> = sim.phones[p].device.opened().into_iter().cloned().collect();
        for g in &opened {
            match sim.true_sheet(&who, g) {
                Ok(sheet) => assert_eq!(sim.phones[p].device.sheet(g), Some(sheet), "{name}: the sheet of {g}"),
                Err(_) => assert_eq!(sim.phones[p].device.sheet(g), None, "{name}: holds {g}, which it may not read"),
            }
        }
        for g in &sim.phones[p].open.clone() {
            assert!(sim.true_sheet(&who, g).is_err() || opened.contains(g), "{name}: opened {g} and does not hold it");
        }
        let readable: Vec<BlattId> = sim.server.snapshot(&who, sim.now).map(|s| s.tallies.into_keys().collect()).unwrap_or_default();
        for g in &readable {
            assert_eq!(sim.phones[p].device.tally(g), sim.server.tally(g), "{name}: how far {g} is");
        }
    }
    // no edit a person saw take effect is lost: the server holds it, or something newer that came from elsewhere
    for p in 0..sim.phones.len() {
        let made = sim.phones[p].made.clone();
        for ((g, key), (op, status)) in made {
            let sheet: Sheet = sim.true_sheet(&admin(), &g).unwrap_or_default();
            let lost = format!("seed {seed}, phone {p}: the mark on {key} in {g} stamped {op} is lost");
            let Some(held) = sheet.marks.get(&key) else { panic!("{lost} (the server holds nothing)") };
            if held.op == op {
                assert!(held.status == status && !held.removed, "{lost} (the stamp is there, the status is not)");
            } else {
                // (a newer stamp can be the person's own: a mark of theirs handed over from another Gebiet)
                assert!(held.op > op, "{lost} (the server holds {:?}, an older edit)", held.op);
            }
        }
    }
}
