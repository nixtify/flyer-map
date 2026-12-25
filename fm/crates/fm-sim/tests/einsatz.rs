//! The gate of the plan for the sync: fifty phones, a day with everything that goes wrong on one, and all of them end with the same state.
use fm_sim::{
    einsatz::{leute, Einsatz},
    Sim,
};

/// A day, and everything that must hold at its end. Returns it for a look at what happened.
fn day(seed: u64) -> Einsatz {
    let mut day = Einsatz::run(seed);
    let stand = day.sim.prove(&format!("a day, seed {seed}"));
    let wrong = day.wrongly_refused();
    assert!(wrong.is_empty(), "seed {seed}: refused, and they only did their work:\n{}", wrong.join("\n"));
    let rows = day.rows();
    assert!(rows.active > 200, "seed {seed}: there was work all the time: {rows:?}");
    // one row for each beat in which something happened (Entwicklungsplan, Zeilenbudget). On top of it only what cannot wait for the beat: whoever
    // fetches the world, pushes without a channel, or reads right after rights moved (a Gebiet taken over). With fifty phones that come and go all day that
    // is not one in three.
    assert!(rows.log * 3 <= rows.active * 4, "seed {seed}: {rows:?}");
    // the state is saved every 32 rows, each time the world and the sheets that were worked on (26 Gebiete, some in both tasks)
    assert!(rows.saved <= (rows.log / 32 + 1) * 43, "seed {seed}: {rows:?}");
    // whoever marks did, and what they did stands (the Helper who loses the right may have lost it before they took anything over)
    let marking = leute::admin_no(2);
    assert_eq!(stand.len(), 50);
    assert!(
        (0..marking).all(|p| stand[p] > 0 || p == leute::helper_no(3)) && stand.iter().sum::<usize>() > 4_000,
        "seed {seed}: marks that stand, per phone: {stand:?}"
    );
    day
}

#[test]
fn fifty_phones_end_a_day_out_with_the_same_state() {
    let day = day(1);
    let seen = &day.sim.stats;
    for (what, least) in [("connections lost", 50), ("crashes", 15), ("fetches lost", 50), ("storage faults felt", 5), ("handed in after the end", 3)] {
        assert!(seen.get(what).copied().unwrap_or(0) >= least, "{what} happened often enough: {seen:?}");
    }
    // out for good at the end are the guests of the two Läufe that ended, and nobody else
    let out: Vec<usize> = (0..50).filter(|p| day.sim.phones[*p].device.is_shut()).collect();
    assert_eq!(out, (0..6).map(leute::guest_no).collect::<Vec<_>>());
}

/// Anything in any order, as in `convergence.rs`, with fifty phones at once.
fn storm(seed: u64) {
    let mut sim = Sim::new(seed, leute::storm());
    for _ in 0..20_000 {
        sim.step();
    }
    sim.settle();
    sim.prove(&format!("a storm, seed {seed}"));
}

/// Many more days and storms, for a run by hand after a change to the sync (`cargo test --release -p fm-sim -- --ignored`).
#[test]
#[ignore = "long: run by hand after a change to the sync"]
fn the_same_over_many_more_days() {
    std::thread::scope(|threads| {
        for part in 0..4 {
            threads.spawn(move || {
                (2 + part..42).step_by(4).for_each(|seed| drop(day(seed)));
                (2 + part..42).step_by(4).for_each(storm);
            });
        }
    });
}
