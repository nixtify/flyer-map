//! A Lauf as a whole in the hands of the lead: its name, taking it back and counting it again, deleting it.
mod support;

use fm_domain::{judge, Art, Body, Caller, Counts, Ctx, Event, GebietIn, LaufId, MarkIn, Reason, Status, Verdict, Why};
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
/// Deleted, its houses stay.
fn remove(b: &Bench, id: &str) -> Body {
    Body::RunRemove { id: l(id), gilt: true, ended_at: b.world.laeufe[&l(id)].ended_at }
}
/// Deleted with its houses.
fn drop_all(b: &Bench, id: &str) -> Body {
    Body::RunRemove { id: l(id), gilt: false, ended_at: b.world.laeufe[&l(id)].ended_at }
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
    let gone = remove(&b, "l3");
    assert_eq!(b.no(&lead(), gone), Reason::RunActive);
    b.ok(&admin(), run_start("l4", "a2"));
    b.ok(&admin(), end("l4"));
    let gone = remove(&b, "l4");
    assert!(matches!(b.no(&lead(), gone), Reason::Forbidden { .. } | Reason::NotFound));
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
fn deleting_a_lauf_leaves_its_houses_or_takes_them_along() {
    let mut b = two_laeufe();
    let gone = remove(&b, "l1");
    b.ok(&lead(), gone);
    assert_eq!((completed(&b), b.world.laeufe.len()), (vec![1, 2, 3], 1));
    assert_eq!(b.no(&anna(), run_start("l1", "a1")), Reason::Exists, "its id is not used again");

    b.ok(&lead(), withdraw("l2"));
    assert_eq!(completed(&b), [1, 3], "house 1 is done by a Lauf nobody lists any more");
    let gone = drop_all(&b, "l2");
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

/// Who deletes it says what becomes of its houses, and whether it was taken back at that moment makes no difference.
#[test]
fn what_becomes_of_the_houses_is_said_with_the_deletion() {
    for back in [false, true] {
        for (gilt, left) in [(true, vec![1, 2, 3]), (false, vec![1, 3])] {
            let mut b = two_laeufe();
            hand_over(&mut b, &[1]);
            if back {
                b.ok(&lead(), withdraw("l2"));
            }
            let body = if gilt { remove(&b, "l2") } else { drop_all(&b, "l2") };
            b.ok(&lead(), body);
            let all: Vec<usize> = (0..9).filter(|n| both(&b, *n) != (false, false)).collect();
            assert_eq!((all, houses_of_l1(&b)), (left.clone(), u32::from(left.len() == 2)), "taken back before: {back}");
        }
    }
}

/// Deleted from what somebody saw a while ago: in the meantime the others went on with it.
#[test]
fn a_lauf_that_went_on_since_is_not_deleted() {
    let mut b = two_laeufe();
    let seen = drop_all(&b, "l2");
    b.ok(&lead(), Body::RunResume { id: l("l2"), at: None });
    assert_eq!(b.no(&lead(), seen.clone()), Reason::RunActive);
    b.now = NOW + 60_000;
    b.ok(&anna(), done_in("l2", 5, NOW + 50_000, "anna"));
    b.ok(&anna(), end("l2"));
    assert!(matches!(b.no(&lead(), seen), Reason::RevMismatch { .. }));
    assert_eq!(completed(&b), [1, 2, 3, 5]);
}
fn houses_of_l1(b: &Bench) -> u32 {
    b.world.laeufe[&l("l1")].houses
}

/// A phone that went on marking after the end, not knowing of it: that was made in no Lauf, whatever became of the one it names.
#[test]
fn what_was_marked_after_the_end_does_not_go_with_the_lauf() {
    let mut b = two_laeufe();
    b.ok(&lead(), withdraw("l2"));
    let gone = drop_all(&b, "l2");
    b.ok(&lead(), gone);
    b.now = NOW + 9_000;
    b.ok(&anna(), done_in("l2", 7, NOW + 5_000, "phone"));
    assert_eq!(completed(&b), [1, 3, 7]);
    let late = MarkIn { nachtrag: true, ..in_lauf("l2", mark(house(8), Status::Completed, stamp(NOW + 5_001, "phone"))) };
    b.run(&anna(), marks("a1", vec![late]));
    assert_eq!(completed(&b), [1, 3, 7], "but not what was added to it on purpose");
}

/// What a Lauf holds is settled when a mark arrives. An end set further back afterwards does not take it out again: whoever takes the Lauf back sees the
/// house go, and it stays gone with the Lauf.
#[test]
fn an_earlier_end_does_not_take_a_mark_out_of_its_lauf() {
    let mut b = Bench::furnished();
    b.now = NOW;
    b.ok(&lead(), run_start("l1", "a1"));
    b.now = NOW + 60_000;
    b.ok(&anna(), done_in("l1", 1, NOW + 50_000, "phone"));
    b.ok(&lead(), Body::RunEnd { id: l("l1"), at: Some(NOW + 40_000) });
    assert_eq!((b.world.laeufe[&l("l1")].ended_at, completed(&b)), (Some(NOW + 40_000), vec![1]));
    b.ok(&lead(), withdraw("l1"));
    assert_eq!(completed(&b), Vec::<usize>::new());
    let gone = drop_all(&b, "l1");
    b.ok(&lead(), gone);
    assert_eq!(completed(&b), Vec::<usize>::new());
    assert!(!b.sheet("a1").marks.contains_key(&house(1)), "nothing is kept of it");
}

/// A phone that never got the answer brings its mark again, when the server has forgotten that it answered. By then the mark would be put elsewhere.
#[test]
fn a_mark_that_comes_twice_stays_in_the_lauf_it_was_put_in() {
    let mut b = Bench::furnished();
    b.now = NOW;
    b.ok(&lead(), run_start("l1", "a1"));
    b.now = NOW + 60_000;
    let twice = done_in("l1", 1, NOW + 50_000, "phone");
    b.ok(&anna(), twice.clone());
    b.ok(&lead(), Body::RunEnd { id: l("l1"), at: Some(NOW + 40_000) });
    assert_eq!(b.ok(&anna(), twice.clone()), (0, 1));
    b.ok(&lead(), withdraw("l1"));
    assert_eq!(completed(&b), Vec::<usize>::new());
    assert_eq!(b.ok(&anna(), twice), (0, 1));
    assert_eq!(completed(&b), Vec::<usize>::new());
}

/// Houses added without a network to an ended Lauf that was taken back meanwhile are taken back with it.
#[test]
fn what_is_added_late_to_a_lauf_taken_back_is_hidden_with_it() {
    let mut b = two_laeufe();
    b.ok(&lead(), withdraw("l2"));
    b.now = NOW + 9_000;
    let late = MarkIn { nachtrag: true, ..in_lauf("l2", mark(house(7), Status::Completed, stamp(NOW + 5_000, "phone"))) };
    b.ok(&anna(), marks("a1", vec![late]));
    assert_eq!(completed(&b), [1, 3]);
    b.ok(&lead(), count_again("l2"));
    assert_eq!(completed(&b), [1, 2, 3, 7]);
}

/// Two Läufe of one sheet can overlap when one of them was begun without a network. Who was at both has a mark that names neither in the one that counts.
#[test]
fn a_mark_from_two_laeufe_at_once_is_in_the_one_that_counts() {
    let mut b = Bench::furnished();
    let collect_at = |id: &str, at: u64| Body::Collect(fm_domain::CollectIn { gebiet: gebiet("h1"), lauf: l(id), persons: 1, at: Some(at) });
    b.ok(&admin(), collect_at("s1", NOW));
    b.now = NOW + 60_000;
    b.ok(&admin(), end("s1"));
    b.ok(&admin(), withdraw("s1"));
    b.ok(&admin(), collect_at("s2", NOW + 30_000));
    b.ok(&admin(), marks("h1", vec![mark(house(1), Status::Completed, stamp(NOW + 40_000, "admin"))]));
    assert_eq!(b.sheet("h1").marks[&house(1)].lauf, Some(l("s2")));
}

/// The state of a house in both Gebiete after it was handed from a1 to a2.
fn both(b: &Bench, n: usize) -> (bool, bool) {
    let done = |g: &str| b.sheets.get(&blatt(g)).and_then(|s| s.marks.get(&house(n))).is_some_and(|m| !m.removed && m.status == Status::Completed);
    (done("a1"), done("a2"))
}
fn hand_over(b: &mut Bench, ns: &[usize]) {
    b.ok(&admin(), Body::Move { from: gebiet("a1"), to: gebiet("a2"), keys: ns.iter().map(|n| house(*n)).collect() });
}

#[test]
fn houses_handed_to_another_gebiet_are_taken_back_there_too() {
    let mut b = two_laeufe();
    hand_over(&mut b, &[1, 2]);
    assert_eq!((both(&b, 1), both(&b, 2), houses(&b)), ((false, true), (false, true), (0, 2)));
    b.ok(&lead(), withdraw("l2"));
    assert_eq!((both(&b, 1), both(&b, 2), houses(&b)), ((false, true), (false, false), (1, 0)), "house 1 was done in l1 before, which went along");
    b.ok(&lead(), count_again("l2"));
    assert_eq!((both(&b, 2), houses(&b)), ((false, true), (0, 2)));
    b.ok(&lead(), withdraw("l2"));
    let gone = drop_all(&b, "l2");
    b.ok(&lead(), gone);
    assert_eq!(both(&b, 2), (false, false));
    assert!(!b.sheet("a2").marks.contains_key(&house(2)), "nothing is kept of it");
}

#[test]
fn a_house_goes_along_while_its_lauf_is_taken_back() {
    let mut b = two_laeufe();
    b.ok(&lead(), withdraw("l2"));
    hand_over(&mut b, &[1, 2]);
    assert_eq!((both(&b, 1), both(&b, 2), houses(&b)), ((false, true), (false, false), (1, 0)));
    b.ok(&lead(), count_again("l2"));
    assert_eq!((both(&b, 1), both(&b, 2), houses(&b)), ((false, true), (false, true), (0, 2)), "and is not back where it does not belong");
}

#[test]
fn what_is_cleaned_away_stays_away_whatever_happens_to_its_lauf() {
    let mut b = two_laeufe();
    // (house 1 by a phone whose clock is ahead of the server's)
    b.ok(&anna(), done_in("l2", 1, NOW + 1_999, "ahead"));
    b.now = NOW + 1_500;
    b.ok(&lead(), withdraw("l2"));
    let clean = |keys: &[usize], marks| Body::Cleanup {
        gebiet: gebiet("a1"),
        keys: Some(keys.iter().map(|n| house(*n)).collect()),
        expect: Counts { marks, notes: 0 },
    };
    b.ok(&admin(), clean(&[1], 1));
    b.ok(&admin(), clean(&[2], 0));
    b.ok(&lead(), count_again("l2"));
    assert_eq!((completed(&b), houses(&b)), (vec![3], (0, 0)), "done in l2 too, but cleaned away while it did not count");
}

/// Known houses are no way around the limit: every further Lauf on them takes room too.
#[test]
fn what_lies_beneath_counts_for_the_limit() {
    let mut b = two_laeufe();
    assert_eq!(b.sheet("a1").layers(), 4);
    b.frame.limits.max_marks_per_gebiet = 5;
    b.ok(&anna(), run_start("l3", "a1"));
    b.ok(&anna(), done_in("l3", 1, NOW + 2_000, "anna"));
    assert_eq!(b.no(&anna(), done_in("l3", 2, NOW + 2_000, "anna")), Reason::LimitReached { limit: 5 });
    b.ok(&anna(), done_in("l3", 1, NOW + 2_001, "anna"));
    b.ok(&anna(), one("a1", 1, Status::Later, NOW + 2_002, "anna"));
    // nor is handing them over
    b.ok(&admin(), done_in("l3", 2, NOW + 2_003, "admin"));
    b.frame.limits.max_marks_per_gebiet = 1;
    let over = Body::Move { from: gebiet("a1"), to: gebiet("a2"), keys: vec![house(2)] };
    assert_eq!(b.no(&admin(), over), Reason::LimitReached { limit: 1 });
}

/// Who heard of the Lauf hears that it is gone, and nobody else.
#[test]
fn that_a_lauf_is_gone_reaches_who_knew_of_it() {
    let mut b = two_laeufe();
    // a guest who collects in the same Gebiet knows its outline, but nothing of the distributing
    let Body::Gebiet { gebiet: a1 } = area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), b.rev("a1")) else { unreachable!() };
    b.ok(&admin(), Body::Gebiet { gebiet: GebietIn { einsammeln: Some(gruppe("nord")), ..a1 } });
    b.ok(&anna(), run_start("l3", "a1!e"));
    let gone = remove(&b, "l1");
    let events = b.run(&lead(), gone).events;
    let event = events.iter().find(|e| matches!(e, Event::LaufRemoved { .. })).expect("gone");
    let sees = |who: &Caller| Ctx::new(&b.frame.org, &b.frame.aktion, who, &b.world, b.now, &b.frame.limits).sees(&b.world, event);
    assert!(sees(&admin()) && sees(&lead()) && sees(&anna()) && sees(&ben()), "an ended Lauf is everybody's to see");
    let collecting = guest("gast", &["l3"]);
    assert!(Ctx::new(&b.frame.org, &b.frame.aktion, &collecting, &b.world, b.now, &b.frame.limits).knows(&b.world.gebiete[&gebiet("a1")].value));
    assert!(!sees(&collecting) && !sees(&guest("gast", &["l2"])) && !sees(&stranger()));
}

#[test]
fn a_lauf_is_taken_back_in_a_deleted_gebiet_too() {
    let mut b = two_laeufe();
    let gone = Body::GebietRemove { id: gebiet("a1"), base_rev: b.rev("a1") };
    b.ok(&admin(), gone);
    b.ok(&admin(), withdraw("l2"));
    assert_eq!(completed(&b), [1, 3]);
    let gone = drop_all(&b, "l2");
    b.ok(&admin(), gone);
}
