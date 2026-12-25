//! The time window and the tasks of an Aktion: each started, closed and switched off on its own, and what that means for marks and Läufe.
mod support;

use fm_domain::{Aufgabe, Body, LaufId, LaufIn, LaufStatus, RahmenIn, Reason, Stand, Status, Why, World};
use support::*;

const HOUR: u64 = 60 * 60 * 1000;

fn set(b: &Bench, change: impl Fn(&mut RahmenIn)) -> Body {
    let mut rahmen = RahmenIn::of(&b.world.rahmen);
    change(&mut rahmen);
    Body::Rahmen { rahmen }
}
fn collecting(b: &Bench, stand: Stand) -> Body {
    set(b, |r| r.einsammeln = stand)
}
/// A mark in one task of the Gebiet a1, stamped then: applied, or why not.
fn mark_at(b: &mut Bench, blatt: &str, n: usize, wall: u64) -> Result<(), Reason> {
    let done = b.run(&admin(), one(blatt, n, Status::Completed, wall, "adam"));
    match done.verdict {
        fm_domain::Verdict::Accepted { refused, .. } => refused.first().map_or(Ok(()), |r| Err(r.reason.clone())),
        fm_domain::Verdict::Rejected { reason } => Err(reason),
    }
}

#[test]
fn an_aktion_of_before_has_both_tasks_running() {
    let old: World = serde_json::from_str(r#"{"gruppen":{},"gebiete":{},"laeufe":{}}"#).expect("a world as it was stored");
    assert!(Aufgabe::ALL.into_iter().all(|a| old.rahmen.runs(a)));
}

#[test]
fn who_runs_the_aktion_sets_its_time_window_and_tasks() {
    let mut b = Bench::furnished();
    let window = set(&b, |r| (r.von, r.bis) = (Some(NOW), Some(NOW + HOUR)));
    for (who, why) in [(lead(), Why::OutOfScope), (anna(), Why::OutOfScope), (stranger(), Why::OutOfScope)] {
        assert_eq!(b.no(&who, window.clone()), forbidden(why));
    }
    assert_eq!(b.ok(&admin(), window.clone()), (1, 0));
    assert_eq!((b.world.rahmen.von, b.world.rahmen.bis, b.world.rahmen.rev), (Some(NOW), Some(NOW + HOUR), 1));
    assert_eq!(b.no(&admin(), window), Reason::RevMismatch { current: 1 });
    let same = set(&b, |_| {});
    assert_eq!(b.ok(&admin(), same), (0, 1));
    let backwards = set(&b, |r| r.bis = r.von);
    assert_eq!(b.no(&admin(), backwards), Reason::BadValue);
    b.now = NOW + 2 * HOUR;
    assert_eq!(mark_at(&mut b, "a1", 1, NOW + 2 * HOUR), Ok(()), "the window is a plan, it switches nothing off");
}

/// Each task on its own: what is closed in one goes on in the other, and what was done before the end still comes in.
#[test]
fn a_task_takes_marks_and_laeufe_while_it_runs() {
    let mut b = Bench::furnished();
    b.ok(&admin(), run_start("l1", "a1"));
    b.ok(&admin(), run_start("l2", "a1!e"));
    b.now = NOW + HOUR;
    let close = collecting(&b, Stand::Abgeschlossen);
    b.ok(&admin(), close);
    let status = |b: &Bench, l: &str| (b.world.laeufe[&LaufId::new(l)].status, b.world.laeufe[&LaufId::new(l)].ended_at);
    assert_eq!(status(&b, "l1"), (LaufStatus::Active, None));
    assert_eq!(status(&b, "l2"), (LaufStatus::Ended, Some(NOW + HOUR)), "its Lauf ends with the task");
    b.now = NOW + 2 * HOUR;
    assert_eq!(b.ok(&admin(), Body::RunEnd { id: LaufId::new("l2"), at: Some(NOW + HOUR / 2) }), (1, 0), "it had ended before, offline");
    assert_eq!(status(&b, "l2"), (LaufStatus::Ended, Some(NOW + HOUR / 2)));
    assert_eq!(b.no(&admin(), Body::RunEnd { id: LaufId::new("l2"), at: Some(NOW + HOUR) }), Reason::RunEnded, "the earlier end counts");
    assert_eq!(mark_at(&mut b, "a1", 1, NOW + 2 * HOUR), Ok(()));
    assert_eq!(mark_at(&mut b, "a1!e", 1, NOW + 2 * HOUR), Err(Reason::AufgabeRuht));
    assert_eq!(mark_at(&mut b, "a1!e", 1, NOW + HOUR), Ok(()), "a phone that was offline");
    let start =
        |id: &str, at| Body::RunStart { run: LaufIn { id: LaufId::new(id), blatt: blatt("a1!e"), persons: 1, join: fm_domain::Join::Team, sonder: false, at } };
    assert_eq!(b.no(&admin(), start("l3", None)), Reason::AufgabeRuht);
    assert_eq!(b.ok(&admin(), start("l3", Some(NOW))), (1, 0), "begun before the end, offline");
    assert_eq!(status(&b, "l3"), (LaufStatus::Ended, Some(NOW + HOUR)), "and it ended with the task");
    assert_eq!(b.ok(&admin(), Body::RunResume { id: LaufId::new("l2"), at: Some(NOW + HOUR - 1) }), (1, 0));
    assert_eq!(status(&b, "l2"), (LaufStatus::Ended, Some(NOW + HOUR)), "gone on with likewise");
    assert_eq!(b.no(&admin(), Body::RunResume { id: LaufId::new("l2"), at: None }), Reason::AufgabeRuht);
    for stand in [Stand::Aus, Stand::Geplant] {
        let other = collecting(&b, stand);
        b.ok(&admin(), other);
        assert_eq!(mark_at(&mut b, "a1!e", 2, NOW + HOUR + 1), Err(Reason::AufgabeRuht), "{stand:?}, at rest since the end");
    }
    let open = collecting(&b, Stand::Laeuft);
    b.ok(&admin(), open);
    assert_eq!(mark_at(&mut b, "a1!e", 2, NOW + 2 * HOUR + 1), Ok(()));
}
