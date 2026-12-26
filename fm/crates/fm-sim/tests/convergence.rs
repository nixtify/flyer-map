//! The proof the architecture rests on: after any weather, every device shows exactly what the server would show its person, and no edit a
//! person saw take effect is lost.
use fm_domain::{BlattId, Sheet, World};
use fm_sim::Sim;
use fm_testkit::*;
use std::collections::BTreeSet;

fn people() -> Vec<fm_domain::Caller> {
    // anna has two phones
    // gerd looks at sued (that stays, whatever changes), and is a guest of whatever Läufe there are: what they may see comes and goes with them
    let mut gerd = guest("gerd", &["l0", "l1", "l2", "l3", "l4", "l5"]);
    gerd.access
        .grants
        .insert(0, fm_rights::Grant::new(fm_rights::Role::Viewer, fm_rights::Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe("sued") }));
    // gero is nothing but a guest: with the last of these Läufe the door is shut, until the app is started again
    let gero = guest("gero", &["l0", "l1", "l2", "l3", "l4", "l5"]);
    vec![admin(), lead(), anna(), anna(), ben(), helper("hugo"), helper("heidi"), viewer(), gerd, gero]
}

/// What is there: a device keeps what was deleted as a tombstone, the server does not show it.
fn live(world: &World) -> World {
    let mut world = world.clone();
    world.gruppen.retain(|_, h| !h.deleted);
    world.gebiete.retain(|_, h| !h.deleted);
    world.laeufe_weg.clear();
    world
}

fn run(seed: u64, steps: usize) -> Sim {
    let mut sim = Sim::new(seed, people());
    for _ in 0..steps {
        sim.step();
    }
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
    // no edit is in two Läufe, however often it came: it could be taken back in one and count in the other
    for g in sim.server.world().gebiete.values().flat_map(|h| h.value.blaetter()).map(|(_, blatt)| blatt).collect::<Vec<_>>() {
        for (key, mark) in sim.true_sheet(&admin(), &g).unwrap_or_default().marks {
            let ops: Vec<_> = mark.darunter.iter().map(|s| &s.op).chain([&mark.op]).collect();
            assert_eq!(ops.iter().collect::<BTreeSet<_>>().len(), ops.len(), "seed {seed}: the marks on {key} in {g}: {mark:?}");
        }
    }
    // no edit a person saw take effect is lost: the server holds it, or something newer that came from elsewhere
    for p in 0..sim.phones.len() {
        let made = sim.phones[p].made.clone();
        for ((g, key), (op, status)) in made {
            let sheet: Sheet = sim.true_sheet(&admin(), &g).unwrap_or_default();
            let lost = format!("seed {seed}, phone {p}: the mark on {key} in {g} stamped {op} is lost");
            if sim.went_with_its_lauf(&sheet, &key, &g, &op) {
                continue;
            }
            if sim.phones[p].is_unheard(&g, &key, &op) {
                continue;
            }
            let Some(held) = sheet.marks.get(&key) else { panic!("{lost} (the server holds nothing)") };
            if held.op == op {
                assert!(held.status == status && !held.removed, "{lost} (the stamp is there, the status is not)");
            } else {
                // (a newer stamp can be the person's own: a mark of theirs handed over from another Gebiet; and it can be of a Lauf that is taken back)
                let newest = held.darunter.iter().map(|s| &s.op).chain([&held.op]).max();
                assert!(newest >= Some(&op), "{lost} (the server holds {newest:?}, an older edit)");
            }
        }
    }
    sim
}

#[test]
fn after_any_weather_every_device_shows_what_the_server_shows_and_nothing_is_lost() {
    // (seeds in which the admin does not switch both tasks off early on: then nobody marks anything any more, and little is shown. And enough of them: a
    // helper is without a Lauf at the end of every third run, so a few runs say little about what helpers did)
    let seeds = [1, 2, 3, 4, 5, 6, 7, 8, 9, 0xC0FFEE, 0xBAD5EED + 1, 20261115];
    let runs: Vec<Sim> = std::thread::scope(|threads| {
        let parts: Vec<_> = seeds.chunks(3).map(|part| threads.spawn(|| part.iter().map(|seed| run(*seed, 10_000)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|part| part.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
    });
    let (mut seen, mut made, mut back) = (std::collections::BTreeMap::new(), vec![0; 10], (0, 0));
    for (seed, sim) in seeds.iter().zip(&runs) {
        for (what, n) in &sim.stats {
            *seen.entry(*what).or_insert(0) += n;
        }
        let world = sim.server.world();
        back.0 += world.laeufe.values().filter(|l| l.zurueck.is_some()).count();
        back.1 += world.laeufe_weg.len();
        let stand: Vec<usize> = sim.phones.iter().map(|p| p.made.len()).collect();
        assert!(
            sim.server.head() > 200 && stand.iter().sum::<usize>() > 100,
            "seed {seed}: things happened (head {}, marks that stand {stand:?})",
            sim.server.head()
        );
        made.iter_mut().zip(&stand).for_each(|(sum, n)| *sum += n);
    }
    assert!(back.0 >= 1 && back.1 >= 2 && back.0 + back.1 >= 5, "Läufe were taken back and deleted: {back:?}");
    // the proof is worth what the phones did: everybody who may mark did, on every phone (in one run a Gruppe may lose its Gebiete early)
    assert!(
        made[..7].iter().all(|n| *n >= 60) && made[7] == 0 && made[8..].iter().all(|n| *n >= 20),
        "marks that stand, per phone: {made:?} (vera only looks, gerd and gero mark as guests)"
    );
    for what in ["crashes", "sleeps", "connections lost", "storage faults felt", "fetches lost", "rights changed", "handed in after the end"] {
        assert!(seen.get(what).copied().unwrap_or(0) >= 20, "{what} happened often enough: {seen:?}");
    }
}

/// Many more seeds, for a run by hand after a change to the sync (`cargo test -p fm-sim -- --ignored`); about a minute of work, shared among threads.
#[test]
#[ignore = "long: run by hand after a change to the sync"]
fn the_same_over_many_more_seeds() {
    std::thread::scope(|threads| {
        for part in 0..4 {
            threads.spawn(move || (100 + part..1_300).step_by(4).for_each(|seed| drop(run(seed, 8_000))));
        }
    });
}
