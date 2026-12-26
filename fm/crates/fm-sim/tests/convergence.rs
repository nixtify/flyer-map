//! The proof the architecture rests on: after any weather, every device shows exactly what the server would show its person, and no edit a
//! person saw take effect is lost.
use fm_sim::Sim;
use fm_testkit::*;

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

/// The phones after a run, and how many marks of each stand.
fn run(seed: u64, steps: usize) -> (Sim, Vec<usize>) {
    let mut sim = Sim::new(seed, people());
    for _ in 0..steps {
        sim.step();
    }
    sim.settle();
    for phone in sim.phones.iter().filter(|phone| phone.device.is_shut()) {
        assert_eq!(phone.who.principal, "gero", "seed {seed}: put out for good, and not even a guest");
    }
    let stand = sim.prove(&format!("seed {seed}"));
    (sim, stand)
}

#[test]
fn after_any_weather_every_device_shows_what_the_server_shows_and_nothing_is_lost() {
    // (seeds in which the admin does not switch both tasks off early on: then nobody marks anything any more, and little is shown)
    let (mut seen, mut made) = (std::collections::BTreeMap::new(), vec![0; 10]);
    for seed in [1, 2, 3, 4, 0xC0FFEE, 0xBAD5EED + 1, 20261115] {
        let (sim, stand) = run(seed, 10_000);
        for (what, n) in &sim.stats {
            *seen.entry(*what).or_insert(0) += n;
        }
        assert!(
            sim.server.head() > 200 && stand.iter().sum::<usize>() > 100,
            "seed {seed}: things happened (head {}, marks that stand {stand:?})",
            sim.server.head()
        );
        made.iter_mut().zip(&stand).for_each(|(sum, n)| *sum += n);
    }
    // the proof is worth what the phones did: everybody who may mark did, on every phone (in one run a Gruppe may lose its Gebiete early, or its lead
    // switches off that its Members start a Lauf, and nobody else has one under way)
    assert!(
        made[..7].iter().all(|n| *n >= 40) && made[7] == 0 && made[8..].iter().all(|n| *n >= 20),
        "marks that stand, per phone: {made:?} (vera only looks, gerd and gero mark as guests)"
    );
    for what in ["crashes", "sleeps", "connections lost", "storage faults felt", "storage outages", "fetches lost", "rights changed", "handed in after the end"]
    {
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
