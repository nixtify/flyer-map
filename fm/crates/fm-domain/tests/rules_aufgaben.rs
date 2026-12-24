//! One Gebiet, two tasks: it is distributed in and collected in, each with its own marks, its own Läufe and its own Zuteilung. `a1!e` is the sheet
//! for collecting in `a1`.
mod support;

use fm_domain::{effective, Art, Body, Caller, Counts, GebietIn, LaufId, Reason, Sheet, Status, Verdict, Why};
use fm_rights::{Capability, Grant};
use support::*;

/// The Gebiet `a1` as the furniture has it (distributed by nord), collected in by `group`.
fn collect_a1_by(group: Option<&str>, base_rev: u64) -> Body {
    let Body::Gebiet { gebiet } = area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), base_rev) else { unreachable!() };
    Body::Gebiet { gebiet: GebietIn { einsammeln: group.map(gruppe), ..gebiet } }
}
fn status(sheet: &Sheet, n: usize) -> Option<Status> {
    sheet.marks.get(&house(n)).filter(|m| !m.removed).map(|m| m.status)
}

#[test]
fn the_same_house_is_distributed_and_collected_without_overwriting() {
    let mut b = Bench::furnished();
    b.ok(&admin(), collect_a1_by(Some("sued"), 1));
    b.ok(&anna(), one("a1", 1, Status::Completed, NOW, "anna"));
    b.ok(&ben(), one("a1!e", 1, Status::Later, NOW + 500, "ben"));
    assert_eq!((status(b.sheet("a1"), 1), status(b.sheet("a1!e"), 1)), (Some(Status::Completed), Some(Status::Later)));
    b.ok(&anna(), one("a1", 1, Status::Open, NOW + 900, "anna"));
    assert_eq!((status(b.sheet("a1"), 1), status(b.sheet("a1!e"), 1)), (Some(Status::Open), Some(Status::Later)), "the later edit wins in its task only");
}

#[test]
fn each_task_is_worked_by_the_gruppe_it_is_given_to() {
    let mut b = Bench::furnished();
    let collect = |who: &str| one("a1!e", 2, Status::Completed, NOW, who);
    assert_eq!(b.no(&anna(), collect("anna")), forbidden(Why::OutOfScope), "given to nobody: distributing there does not let one collect");
    b.ok(&admin(), collect_a1_by(Some("sued"), 1));
    assert_eq!(b.no(&anna(), collect("anna")), forbidden(Why::OutOfScope));
    assert_eq!(b.ok(&ben(), collect("ben")), (1, 0));
    assert_eq!(b.no(&ben(), one("a1", 2, Status::Completed, NOW, "ben")), forbidden(Why::OutOfScope), "and collecting does not let one distribute");
    assert_eq!(b.no(&ben(), run_start("l1", "a1")), forbidden(Why::OutOfScope));
    // a Gebiet drawn for collecting has one sheet, its own
    assert_eq!(b.no(&admin(), marks("h1!e", vec![mark(house(1), Status::Completed, stamp(NOW, "adam"))])), Reason::NotFound);
}

#[test]
fn giving_the_collecting_to_a_gruppe_needs_the_right_to_draw_on_both_sides() {
    let mut b = Bench::furnished();
    assert_eq!(b.no(&lead(), collect_a1_by(Some("nord"), 1)), forbidden(Why::OutOfScope), "what is given to nobody is the Admin's to give");
    assert_eq!(b.no(&admin(), collect_a1_by(Some("nix"), 1)), Reason::BadParent);
    let given = b.run(&admin(), collect_a1_by(Some("nord"), 1));
    assert!(given.rights_moved && matches!(given.verdict, Verdict::Accepted { applied: 1, .. }), "who may read the second sheet changed");
    assert_eq!(b.no(&lead(), collect_a1_by(Some("sued"), 2)), forbidden(Why::OutOfScope), "not into another Gruppe's hands");
    assert_eq!(b.no(&lead(), collect_a1_by(None, 2)), forbidden(Why::OutOfScope));
    b.ok(&admin(), new_gruppe("ost"));
    b.ok(&admin(), collect_a1_by(Some("ost"), 2));
    assert_eq!(b.no(&admin(), Body::GruppeRemove { id: gruppe("ost"), base_rev: 1 }), Reason::HasChildren, "it still collects somewhere");
    // a lead draws a Gebiet for collecting for the own Gruppe
    assert_eq!(b.ok(&lead(), collected_by(area("s1", Art::Abholen, None, None, square(5, 5), 0), "nord")), (1, 0));
    assert_eq!(b.ok(&anna(), one("s1", 1, Status::Completed, NOW, "anna")), (1, 0));
    assert_eq!(b.no(&lead(), collected_by(area("s2", Art::Abholen, None, None, square(6, 5), 0), "sued")), forbidden(Why::OutOfScope));
}

/// Parts of a main area decide whether it can be deleted or taken over: only who may draw the main area draws them.
#[test]
fn a_lead_draws_parts_only_in_a_main_area_of_the_own_gruppe() {
    let mut b = Bench::furnished();
    let part = |id: &str, main: &str, n: u32| collected_by(area(id, Art::Abholen, None, Some(main), inner(0, 2, n), 0), "nord");
    assert_eq!(b.no(&lead(), part("t1", "h", 2)), Reason::BadParent, "h is left to the Helpers: she does not know of it");
    assert_eq!(b.no(&lead(), part("t1", "nix", 2)), Reason::BadParent, "and hears the same as for one that is not there");
    b.ok(&admin(), collected_by(area("h", Art::Abholen, None, None, square(0, 2), 1), "sued"));
    assert_eq!(b.no(&lead(), part("t1", "h", 2)), forbidden(Why::OutOfScope), "another Gruppe's: she sees it and draws nothing in it");
    b.ok(&admin(), collected_by(area("h", Art::Abholen, None, None, square(0, 2), 2), "nord"));
    assert_eq!(b.ok(&lead(), part("t1", "h", 2)), (1, 0));
}

#[test]
fn a_helper_collects_where_no_gruppe_does() {
    let mut b = Bench::furnished();
    let hugo = helper("hugo");
    b.ok(&hugo, Body::Collect { gebiet: gebiet("a1") });
    assert_eq!(b.ok(&hugo, one("a1!e", 1, Status::Completed, NOW, "hugo")), (1, 0));
    assert_eq!(b.no(&hugo, one("a1", 1, Status::Completed, NOW, "hugo")), forbidden(Why::WrongArt), "taken over to collect, not to distribute");
    assert_eq!(b.no(&admin(), collect_a1_by(Some("sued"), 1)), Reason::InUse, "not given away under the hands of who holds it");
    b.ok(&hugo, Body::Release { gebiet: gebiet("a1") });
    b.ok(&admin(), collect_a1_by(Some("sued"), 1));
    assert_eq!(b.no(&hugo, Body::Collect { gebiet: gebiet("a1") }), Reason::NotFree);
}

/// Taking a Gebiet over gives what a Helper needs there, but not what was taken from this person, and not beyond the end of their right.
#[test]
fn what_was_taken_from_a_helper_does_not_come_back_with_a_gebiet() {
    let mut b = Bench::furnished();
    let mut hugo = helper("hugo");
    hugo.access.grants[0].minus.push(Capability::Annotate);
    b.ok(&hugo, Body::Collect { gebiet: gebiet("a1") });
    assert_eq!(b.ok(&hugo, one("a1!e", 1, Status::Completed, NOW, "hugo")), (1, 0));
    let derived = |b: &Bench, hugo: &Caller| -> Grant { effective(hugo, &b.world, &org(), &aktion(), NOW).grants.pop().expect("the one of the Gebiet") };
    assert!(derived(&b, &hugo).has(Capability::Mark) && !derived(&b, &hugo).has(Capability::Annotate));
    hugo.access.grants[0].not_after = Some(NOW + 5);
    assert_eq!(derived(&b, &hugo).not_after, Some(NOW + 5));
}

#[test]
fn each_task_has_its_own_lauf_and_the_houses_are_counted_apart() {
    let mut b = Bench::furnished();
    b.ok(&admin(), collect_a1_by(Some("sued"), 1));
    b.ok(&anna(), run_start("l1", "a1"));
    b.ok(&ben(), run_start("l2", "a1!e"));
    b.now = NOW + 1_000;
    b.ok(&anna(), marks("a1", (1..=3).map(|n| in_lauf("l1", mark(house(n), Status::Completed, stamp(NOW + 500, "anna")))).collect()));
    b.ok(&ben(), marks("a1!e", vec![in_lauf("l2", mark(house(1), Status::Completed, stamp(NOW + 600, "ben")))]));
    let houses = |b: &Bench, id: &str| b.world.laeufe[&LaufId::new(id)].houses;
    assert_eq!((houses(&b, "l1"), houses(&b, "l2")), (3, 1));
    assert_eq!(b.no(&anna(), Body::RunEnd { id: LaufId::new("l2"), at: None }), forbidden(Why::OutOfScope));
}

#[test]
fn a_house_that_leaves_a_gebiet_leaves_it_in_both_tasks() {
    let mut b = Bench::furnished();
    b.ok(&admin(), collected_by(area("a3", Art::Austeilen, Some("nord"), None, square(2, 0), 0), "sued"));
    b.ok(&admin(), one("a1", 1, Status::Completed, NOW, "adam"));
    b.ok(&admin(), one("a1!e", 1, Status::Later, NOW + 1, "adam"));
    assert_eq!(b.ok(&admin(), Body::Move { from: gebiet("a1"), to: gebiet("a3"), keys: vec![house(1), house(9)] }), (2, 1));
    assert_eq!((status(b.sheet("a3"), 1), status(b.sheet("a3!e"), 1)), (Some(Status::Completed), Some(Status::Later)), "each in its own task");
    assert_eq!(b.sheet("a1").counts() + b.sheet("a1!e").counts(), Counts::default());
    // deleting counts both heaps, and cleaning up removes both
    let gone = b.run(&admin(), Body::GebietRemove { id: gebiet("a3"), base_rev: 1 });
    assert!(matches!(gone.verdict, Verdict::Accepted { orphans: Some(Counts { marks: 2, notes: 0 }), .. }), "{:?}", gone.verdict);
    let clean = |marks| Body::Cleanup { gebiet: gebiet("a3"), keys: None, expect: Counts { marks, notes: 0 } };
    assert_eq!(b.no(&admin(), clean(1)), Reason::ConfirmMismatch { marks: 2, notes: 0 });
    assert_eq!(b.ok(&admin(), clean(2)), (2, 0));
    assert_eq!(b.sheet("a3").counts() + b.sheet("a3!e").counts(), Counts::default());
}

/// What was stored before there were two tasks still reads: the names of the sheets did not change.
#[test]
fn what_was_written_before_the_tasks_is_about_the_task_the_gebiet_was_drawn_for() {
    let event = r#"{"t":"mark-set","gebiet":"a1","key":"h:w1","status":"completed","op":"x"}"#;
    let event: fm_domain::Event = serde_json::from_str(event).expect("an event as it was stored");
    assert_eq!(event.sheet(), Some(&blatt("a1")));
    let lauf = r#"{"id":"l1","gebiet":"h1","persons":2,"join":"team","status":"active","started_at":5,"houses":0,"by":"adam","rev":1}"#;
    let lauf: fm_domain::Lauf = serde_json::from_str(lauf).expect("a Lauf as it was stored");
    assert!(lauf.blatt.is_own() && lauf.blatt.gebiet == gebiet("h1"));
}
