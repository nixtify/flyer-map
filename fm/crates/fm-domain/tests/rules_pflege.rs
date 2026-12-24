//! A Lauf as a whole in the hands of the lead: its name, taking it back and counting it again, deleting it.
mod support;

use fm_domain::{judge, Body, Ctx, Event, LaufId, Reason, Status, Verdict, Why};
use support::*;

fn l(id: &str) -> LaufId {
    LaufId::new(id)
}
fn end(id: &str) -> Body {
    Body::RunEnd { id: l(id), at: None }
}
fn rename(id: &str, name: Option<&str>) -> Body {
    Body::RunRename { id: l(id), name: name.map(Into::into) }
}
fn withdraw(id: &str) -> Body {
    Body::RunWithdraw { id: l(id), gilt: false }
}
fn count_again(id: &str) -> Body {
    Body::RunWithdraw { id: l(id), gilt: true }
}
fn remove(b: &Bench, id: &str) -> Body {
    Body::RunRemove { id: l(id), base_rev: b.world.laeufe[&l(id)].rev }
}
fn done_in(lauf: &str, n: usize, wall: u64, who: &str) -> Body {
    marks("a1", vec![in_lauf(lauf, mark(house(n), Status::Completed, stamp(wall, who)))])
}
/// The houses that stand completed.
fn completed(b: &Bench) -> Vec<usize> {
    (0..9).filter(|n| b.sheet("a1").marks.get(&house(*n)).is_some_and(|m| !m.removed && m.status == Status::Completed)).collect()
}
const NOT_ALLOWED: Reason = Reason::Forbidden { why: Why::MissingCapability };

/// House 1 done in l1; houses 1 and 2 in l2; house 3 in none. Both Läufe are over.
fn two_laeufe() -> Bench {
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    b.ok(&anna(), done_in("l1", 1, NOW + 10, "anna"));
    b.now = NOW + 1_000;
    b.ok(&anna(), end("l1"));
    b.ok(&anna(), run_start("l2", "a1"));
    b.ok(&anna(), done_in("l2", 1, NOW + 1_010, "anna"));
    b.ok(&anna(), done_in("l2", 2, NOW + 1_020, "anna"));
    b.ok(&anna(), one("a1", 3, Status::Completed, NOW + 1_030, "anna"));
    b.now = NOW + 2_000;
    b.ok(&anna(), end("l2"));
    b
}
fn houses(b: &Bench) -> (u32, u32) {
    (b.world.laeufe[&l("l1")].houses, b.world.laeufe[&l("l2")].houses)
}

#[test]
fn the_lead_names_a_lauf_whether_it_runs_or_not() {
    let mut b = Bench::furnished();
    b.ok(&anna(), run_start("l1", "a1"));
    assert_eq!(b.no(&anna(), rename("l1", Some("Meiner"))), NOT_ALLOWED);
    b.ok(&lead(), rename("l1", Some("  Heiligabend ")));
    assert_eq!(b.world.laeufe[&l("l1")].name.as_deref(), Some("Heiligabend"));
    assert_eq!(b.ok(&lead(), rename("l1", Some("Heiligabend"))), (0, 1));
    assert_eq!(b.no(&lead(), rename("l1", Some(" "))), Reason::BadName);
    b.ok(&anna(), end("l1"));
    b.ok(&lead(), rename("l1", None));
    assert_eq!(b.world.laeufe[&l("l1")].name, None);
    assert_eq!(b.no(&lead(), rename("l9", None)), Reason::NotFound);
}

#[test]
fn a_lauf_taken_back_leaves_every_house_as_it_was_and_can_count_again() {
    let mut b = two_laeufe();
    assert_eq!((completed(&b), houses(&b)), (vec![1, 2, 3], (0, 2)));
    let done = b.run(&lead(), withdraw("l2"));
    assert_eq!(completed(&b), [1, 3], "house 1 was done before, house 3 in no Lauf");
    assert_eq!(houses(&b), (1, 0));
    assert_eq!(b.world.laeufe[&l("l2")].zurueck, Some(b.now));
    assert_eq!(done.events.iter().filter(|e| matches!(e, Event::LaufGilt { .. })).count(), 1, "one word, not one per house");
    assert_eq!(b.ok(&lead(), withdraw("l2")), (0, 1));
    // what others did in the meantime stays
    b.ok(&admin(), one("a1", 2, Status::Later, NOW + 1_900, "admin"));
    b.ok(&lead(), count_again("l2"));
    assert_eq!((completed(&b), houses(&b)), (vec![1, 3], (0, 1)));
    assert_eq!(b.sheet("a1").marks[&house(2)].status, Status::Later);
    assert_eq!(b.world.laeufe[&l("l2")].zurueck, None);
}

#[test]
fn only_the_lead_there_takes_back_or_deletes_and_only_what_is_over() {
    let mut b = two_laeufe();
    let gone = remove(&b, "l2");
    for body in [withdraw("l2"), gone] {
        assert_eq!(b.no(&anna(), body.clone()), NOT_ALLOWED);
        assert_ne!(b.no(&ben(), body.clone()), Reason::RunActive);
        assert_ne!(b.no(&guest("gast", &["l2"]), body), Reason::RunActive);
    }
    b.ok(&anna(), run_start("l3", "a1"));
    assert_eq!(b.no(&lead(), withdraw("l3")), Reason::RunActive);
    let running = remove(&b, "l3");
    assert_eq!(b.no(&lead(), running), Reason::RunActive);
    b.ok(&admin(), run_start("l4", "a2"));
    b.ok(&admin(), end("l4"));
    let elsewhere = remove(&b, "l4");
    assert!(matches!(b.no(&lead(), elsewhere), Reason::Forbidden { .. } | Reason::NotFound));
    b.ok(&admin(), withdraw("l4"));
}

#[test]
fn a_mark_that_comes_late_for_a_lauf_taken_back_does_not_count_until_the_lauf_does() {
    let mut b = two_laeufe();
    b.ok(&lead(), withdraw("l2"));
    b.ok(&anna(), done_in("l2", 5, NOW + 1_500, "phone"));
    assert_eq!((completed(&b), houses(&b)), (vec![1, 3], (1, 0)));
    // an earlier Lauf brings in late what the later one had marked too
    b.ok(&anna(), done_in("l1", 2, NOW + 500, "phone"));
    assert_eq!((completed(&b), houses(&b)), (vec![1, 2, 3], (2, 0)));
    b.ok(&lead(), count_again("l2"));
    assert_eq!((completed(&b), houses(&b)), (vec![1, 2, 3, 5], (0, 3)));
}

#[test]
fn what_lost_to_another_lauf_counts_when_that_one_is_taken_back() {
    let mut b = two_laeufe();
    // from a phone that was offline in l1, after l2 had the house
    assert_eq!(b.ok(&anna(), done_in("l1", 2, NOW + 500, "phone")), (1, 0));
    assert_eq!(b.ok(&anna(), done_in("l1", 2, NOW + 400, "phone")), (0, 1), "older than its own is still nothing");
    assert_eq!(houses(&b), (0, 2));
    b.ok(&lead(), withdraw("l2"));
    assert_eq!((completed(&b), houses(&b)), (vec![1, 2, 3], (2, 0)));
}

#[test]
fn nothing_is_added_to_a_lauf_taken_back_and_nobody_goes_on_with_it() {
    let mut b = two_laeufe();
    let may_add = |b: &Bench| judge::may_add(&b.world, &Ctx::new(&b.frame.org, &b.frame.aktion, &lead(), &b.world, b.now, &b.frame.limits), &l("l2"));
    assert_eq!(may_add(&b), Ok(()));
    b.ok(&lead(), withdraw("l2"));
    assert_eq!(may_add(&b), Err(Reason::RunEnded));
    assert_eq!(b.no(&lead(), Body::RunEstimate { id: l("l2"), ran: 60_000 }), Reason::RunEnded);
    assert_eq!(b.no(&lead(), Body::RunResume { id: l("l2"), at: None }), Reason::RunEnded);
    b.ok(&lead(), count_again("l2"));
    b.ok(&lead(), Body::RunResume { id: l("l2"), at: None });
}

#[test]
fn deleting_a_lauf_leaves_its_houses_unless_it_was_taken_back() {
    let mut b = two_laeufe();
    let seen = remove(&b, "l1");
    b.ok(&lead(), rename("l1", Some("Neu")));
    assert!(matches!(b.no(&lead(), seen), Reason::RevMismatch { .. }), "somebody changed it meanwhile");
    let gone = remove(&b, "l1");
    b.ok(&lead(), gone);
    assert_eq!((completed(&b), b.world.laeufe.len()), (vec![1, 2, 3], 1));
    assert_eq!(b.no(&anna(), run_start("l1", "a1")), Reason::Exists, "its id is not used again");

    b.ok(&lead(), withdraw("l2"));
    assert_eq!(completed(&b), [1, 3], "house 1 is done by a Lauf nobody lists any more");
    let gone = remove(&b, "l2");
    b.ok(&lead(), gone);
    assert_eq!(completed(&b), [1, 3]);
    assert!(b.world.laeufe.is_empty() && !b.sheet("a1").marks.contains_key(&house(2)), "nothing is kept of it");
    // the phone that was offline all the while
    match b.run(&anna(), done_in("l2", 6, NOW + 1_500, "phone")).verdict {
        Verdict::Accepted { applied: 0, refused, .. } => assert_eq!(refused[0].reason, Reason::Deleted),
        other => panic!("{other:?}"),
    }
    assert_eq!(completed(&b), [1, 3]);
}

#[test]
fn nothing_is_taken_back_in_a_deleted_gebiet() {
    let mut b = two_laeufe();
    let gone = Body::GebietRemove { id: gebiet("a1"), base_rev: b.rev("a1") };
    b.ok(&admin(), gone);
    assert_eq!(b.no(&admin(), withdraw("l2")), Reason::Deleted);
    let gone = remove(&b, "l2");
    b.ok(&admin(), gone);
}
