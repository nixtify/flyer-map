//! The same proof with the app open in two tabs of one browser: whichever tab the person works in, whatever is frozen, killed or relieved, nothing is
//! lost, and only one of them ever sends an edit.
mod truth;

use fm_sim::Sim;
use fm_testkit::*;

fn run(seed: u64, steps: usize) -> Sim {
    let mut sim = Sim::new(seed, vec![admin(), anna(), anna(), ben(), helper("hugo"), helper("hugo"), lead(), lead()]);
    for (first, second) in [(1, 2), (4, 5), (6, 7)] {
        sim.share(first, second);
    }
    for _ in 0..steps {
        sim.step();
    }
    truth::check(&mut sim, seed);
    for (first, second) in [(1, 2), (4, 5), (6, 7)] {
        let out_with = |p: usize| sim.phones[p].device.outbox().lauf.clone();
        assert_eq!(out_with(first), out_with(second), "seed {seed}: where the person is");
        assert_ne!(sim.phones[first].device.leads(), sim.phones[second].device.leads(), "seed {seed}: one of the two tabs leads");
    }
    sim
}

#[test]
fn two_tabs_lose_nothing_and_show_the_same() {
    let (mut seen, mut made) = (std::collections::BTreeMap::new(), [0; 8]);
    for seed in [1, 2, 3, 5, 8, 13, 21] {
        let sim = run(seed, 10_000);
        for (what, n) in &sim.stats {
            *seen.entry(*what).or_insert(0) += n;
        }
        made.iter_mut().zip(&sim.phones).for_each(|(sum, p)| *sum += p.made.len());
    }
    assert!(made.iter().all(|n| *n >= 10), "marks that stand, per tab: {made:?}");
    for what in ["tabs reopened", "tabs frozen", "leaders relieved", "tabs that heard late", "notes taken", "rights changed"] {
        assert!(seen.get(what).copied().unwrap_or(0) >= 20, "{what} happened often enough: {seen:?}");
    }
}

/// Many more seeds, for a run by hand after a change to the sync (`cargo test -p fm-sim -- --ignored`).
#[test]
#[ignore = "long: run by hand after a change to the sync"]
fn the_same_over_many_more_seeds() {
    std::thread::scope(|threads| {
        for part in 0..4 {
            threads.spawn(move || (1000 + part..1200).step_by(4).for_each(|seed| drop(run(seed, 8_000))));
        }
    });
}
