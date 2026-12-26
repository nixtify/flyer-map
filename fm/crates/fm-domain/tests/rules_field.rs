//! The rules of the field work, one scenario per kind of command: who may, what is refused and why, what is counted.
mod support;

use fm_domain::{
    note::{Flag, Pin, PinArt, PinStatus, Punkt},
    Art, Body, Counts, Event, Key, LaufId, NoteId, NoteIn, Reason, Refused, Status, Verdict, Why,
};
use support::*;

#[test]
fn marking_needs_the_right_in_that_gebiet_and_who_may_not_see_it_learns_nothing() {
    let mut b = Bench::furnished();
    assert_eq!(b.ok(&anna(), one("a1", 1, Status::Completed, NOW, "anna")), (1, 0));
    assert_eq!(b.no(&anna(), one("a2", 1, Status::Completed, NOW, "anna")), forbidden(Why::OutOfScope), "a member of another Gruppe");
    assert_eq!(b.no(&viewer(), one("a1", 1, Status::Later, NOW + 1, "vera")), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&stranger(), one("a1", 1, Status::Later, NOW + 1, "x")), forbidden(Why::OutOfScope), "runs another Aktion");
    assert_eq!(b.no(&helper("hugo"), one("a1", 1, Status::Later, NOW + 1, "h")), forbidden(Why::WrongArt), "a Helper collects; distributing is not theirs");
    assert_eq!(b.no(&anna(), one("h1", 1, Status::Later, NOW + 1, "anna")), Reason::NotFound, "what is left to the Helpers does not concern a Member");
    assert_eq!(b.no(&anna(), one("nope", 1, Status::Later, NOW + 1, "anna")), Reason::NotFound);
    assert_eq!(b.no(&anna(), marks("a1", vec![])), Reason::BadValue);
    let many = (0..501).map(|n| mark(house(n), Status::Completed, stamp(NOW, "anna"))).collect();
    assert_eq!(b.no(&anna(), marks("a1", many)), Reason::TooLarge { limit: 500 });
    assert_eq!(b.ok(&admin(), one("a2", 1, Status::Completed, NOW, "adm")), (1, 0), "the same house key in another Gebiet is another mark");
}

#[test]
fn each_edit_of_a_batch_is_judged_on_its_own_and_sending_it_again_changes_nothing() {
    let mut b = Bench::furnished();
    let batch = || {
        marks(
            "a1",
            vec![
                mark(house(1), Status::Completed, stamp(NOW + 1, "anna")),
                mark(house(1), Status::Later, stamp(NOW + 2, "anna")),
                mark(Key::new("x:1"), Status::Completed, stamp(NOW, "anna")),
                mark(house(2), Status::Completed, stamp(NOW + 11 * 60 * 1000, "anna")),
                mark(house(3), Status::Completed, stamp(NOW, "anna")),
            ],
        )
    };
    let first = b.run(&anna(), batch());
    let refused = vec![Refused { index: 2, reason: Reason::BadKey }, Refused { index: 3, reason: Reason::ClockSkew }];
    assert_eq!(first.verdict, Verdict::Accepted { applied: 2, stale: 1, refused: refused.clone(), orphans: None });
    let keys: Vec<_> = first.events.iter().filter_map(|e| if let Event::MarkSet { key, .. } = e { Some(key.clone()) } else { None }).collect();
    assert_eq!(keys, [house(3), house(1)], "oldest stamp first: the order in the log is the order of the race");
    assert!(matches!(first.events.as_slice(), [_, _, Event::LaufSet { lauf, .. }] if lauf.houses == 1), "then what the Lauf counts: {:?}", first.events);
    assert_eq!(b.sheet("a1").marks[&house(1)].status, Status::Later);
    let again = b.run(&anna(), batch());
    assert_eq!(again.verdict, Verdict::Accepted { applied: 0, stale: 3, refused, orphans: None });
    assert!(again.events.is_empty());
    assert_eq!(b.ok(&anna(), one("a1", 1, Status::Open, NOW, "old")), (0, 1), "an older edit loses whoever sends it");
    b.frame.limits.max_marks_per_gebiet = 3;
    assert_eq!(b.ok(&anna(), one("a1", 4, Status::Completed, NOW, "anna")), (1, 0));
    assert_eq!(b.no(&anna(), one("a1", 5, Status::Completed, NOW, "anna")), Reason::LimitReached { limit: 3 });
    assert_eq!(b.ok(&anna(), one("a1", 4, Status::Open, NOW + 5, "anna")), (1, 0), "a key that is held does not grow the Gebiet");
}

fn note(id: &str, key: Key, g: &str, text: &str, flag: Option<Flag>, wall: u64, deleted: bool) -> Body {
    Body::Note { note: NoteIn { id: NoteId::new(id), key, blatt: blatt(g), flag, text: text.into(), rev: stamp(wall, "anna"), deleted, pin: None } }
}

/// A Sondermarker without a word of its own.
fn pin(id: &str, key: Key, art: PinArt, punkt: Option<Punkt>, status: PinStatus, wall: u64) -> Body {
    let pin = Some(Pin { art, title: String::new(), punkt, status });
    Body::Note { note: NoteIn { id: NoteId::new(id), key, blatt: blatt("a1"), flag: None, text: String::new(), rev: stamp(wall, "anna"), deleted: false, pin } }
}

#[test]
fn a_sondermarker_sits_at_a_house_a_street_a_point_or_the_gebiet_and_is_open_until_it_is_done() {
    use PinArt::*;
    use PinStatus::*;
    let mut b = Bench::furnished();
    assert_eq!(b.ok(&anna(), pin("p1", house(1), Vergessen, None, Open, NOW)), (1, 0), "a kind is enough");
    assert_eq!(b.ok(&anna(), pin("p1", house(1), Vergessen, None, Done, NOW + 1)), (1, 0), "whoever saw to it says so");
    let status = |b: &Bench, id: &str| b.sheet("a1").notes[&NoteId::new(id)].pin.as_ref().map(|p| p.status);
    assert_eq!(status(&b, "p1"), Some(Done));
    assert_eq!(b.ok(&anna(), pin("p2", Key::segment("1"), NichtAbgeholt, None, Open, NOW)), (1, 0));
    assert_eq!(b.ok(&anna(), pin("p3", Key::new("a:a1"), NichtAbgeholt, None, Open, NOW)), (1, 0));
    assert_eq!(b.no(&anna(), pin("p4", house(1), Besonderheit, None, Open, NOW)), Reason::BadText, "which one, only words can say");
    let (inside, outside) = (Some(Punkt::new([13.005, 51.005])), Some(Punkt::new([13.015, 51.005])));
    assert_eq!(b.no(&anna(), pin("p4", house(1), Vergessen, inside, Open, NOW)), Reason::BadKey);
    assert_eq!(b.no(&anna(), pin("p4", Key::new("a:a1"), Vergessen, outside, Open, NOW)), Reason::BadValue, "in the Gebiet beside it");
    assert_eq!(b.ok(&anna(), pin("p4", Key::new("a:a1"), Vergessen, inside, Open, NOW)), (1, 0));
    // the Gebiet is drawn smaller: what is outside now can still be done
    let smaller = vec![[13.0, 51.0], [13.004, 51.0], [13.004, 51.004], [13.0, 51.004], [13.0, 51.0]];
    b.ok(&admin(), area("a1", Art::Austeilen, Some("nord"), None, smaller, 1));
    assert_eq!(b.ok(&anna(), pin("p4", Key::new("a:a1"), Vergessen, inside, Done, NOW + 1)), (1, 0));
    assert_eq!(b.no(&anna(), note("p1", house(1), "a1", "nur Text", None, NOW + 2, false)), Reason::Exists, "a Sondermarker stays one");
    assert_eq!(b.no(&viewer(), pin("p5", house(1), Vergessen, None, Open, NOW)), forbidden(Why::MissingCapability), "who only looks sets none");
    let mut gone = pin("p1", house(1), Vergessen, None, Open, NOW + 3);
    if let Body::Note { note } = &mut gone {
        note.deleted = true;
    }
    assert_eq!(b.ok(&anna(), gone), (1, 0), "deleted as any note");
    assert!(b.sheet("a1").notes[&NoteId::new("p1")].pin.is_none());
    b.ok(&admin(), Body::Cleanup { gebiet: gebiet("a1"), keys: Some(vec![Key::segment("1")]), expect: Counts { marks: 0, notes: 1 } });
    assert!(b.sheet("a1").notes[&NoteId::new("p2")].pin.is_none(), "a clean-up leaves no word behind");
}

/// What is written is for those who work there: the Gruppe, the Leitung, and whoever collects along while they do. The marks are everybody's who may look.
#[test]
fn notes_are_read_by_those_who_work_there() {
    let mut b = Bench::furnished();
    let note = |g: &str| Event::NoteSet { note: fm_domain::Notiz { blatt: blatt(g), ..written() } };
    let mark = |g: &str| Event::MarkSet { blatt: blatt(g), key: house(1), status: Status::Completed, op: stamp(NOW, "x"), by: None, lauf: None };
    let sees = |b: &Bench, who: &fm_domain::Caller, event: &Event| {
        let (org, aktion) = (org(), aktion());
        fm_domain::Ctx::new(&org, &aktion, who, &b.world, b.now, &b.frame.limits).sees(&b.world, event)
    };
    let hugo = helper("hugo");
    for (who, g, reads) in [(admin(), "a1", true), (lead(), "a1", true), (anna(), "a1", true), (viewer(), "a1", false), (hugo.clone(), "h1", false)] {
        assert_eq!((sees(&b, &who, &mark(g)), sees(&b, &who, &note(g))), (true, reads), "{} in {g}", who.principal);
    }
    b.ok(&hugo, collect("s1", "h1"));
    assert!(sees(&b, &hugo, &note("h1")) && !sees(&b, &hugo, &note("h2")), "where he collects, and nowhere else");
    b.ok(&hugo, release("h1"));
    assert!(!sees(&b, &hugo, &note("h1")) && sees(&b, &hugo, &mark("h1")));
}

fn written() -> fm_domain::Notiz {
    let (id, key, rev) = (NoteId::new("n"), house(1), stamp(NOW, "x"));
    fm_domain::Notiz { id, key, blatt: blatt("a1"), flag: None, text: "Hinterhof".into(), rev, deleted: false, by: "x".into(), pin: None }
}

#[test]
fn a_note_is_won_by_the_newest_stamp_and_deleting_is_an_edit() {
    let mut b = Bench::furnished();
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "  Hund im Hof ", None, NOW, false)), (1, 0));
    assert_eq!(b.sheet("a1").notes[&NoteId::new("n1")].text, "Hund im Hof");
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "Hund im Hof", None, NOW, false)), (0, 1));
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "older", None, NOW - 5, false)), (0, 1));
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "", Some(Flag::Locked), NOW + 5, false)), (1, 0), "a flag alone is a note");
    assert_eq!(b.no(&anna(), note("n1", house(2), "a1", "x", None, NOW + 9, false)), Reason::Exists, "the id belongs to a note on another key");
    assert_eq!(b.no(&anna(), note("n2", house(1), "a1", " \n ", None, NOW, false)), Reason::BadText);
    assert_eq!(b.no(&anna(), note("n2", Key::new("a:a2"), "a1", "x", None, NOW, false)), Reason::BadKey, "a note on a Gebiet is in that Gebiet");
    assert_eq!(b.ok(&anna(), note("n2", Key::new("a:a1"), "a1", "Schlüssel bei Nr. 3", None, NOW, false)), (1, 0));
    assert_eq!(b.no(&viewer(), note("n3", house(1), "a1", "x", None, NOW, false)), forbidden(Why::MissingCapability));
    assert_eq!(b.ok(&anna(), note("n1", house(1), "a1", "ignored", Some(Flag::Info), NOW + 9, true)), (1, 0));
    let gone = &b.sheet("a1").notes[&NoteId::new("n1")];
    assert!(gone.deleted && gone.text.is_empty() && gone.flag.is_none());
    assert_eq!(b.sheet("a1").counts(), Counts { marks: 0, notes: 1 });
}

#[test]
fn a_clean_up_removes_what_was_agreed_to_and_it_stays_removed() {
    let mut b = Bench::furnished();
    for n in 1..=3 {
        b.ok(&anna(), one("a1", n, Status::Completed, NOW, "anna"));
    }
    // the clock of anna's phone runs five minutes ahead
    b.ok(&anna(), one("a1", 5, Status::Completed, NOW + 5 * 60 * 1000, "anna"));
    let clean = |keys: Option<Vec<Key>>, marks: u32| Body::Cleanup { gebiet: gebiet("a1"), keys, expect: Counts { marks, notes: 0 } };
    assert_eq!(b.no(&anna(), clean(Some(vec![house(1)]), 1)), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&admin(), clean(None, 4)), Reason::NotDeleted);
    assert_eq!(b.no(&admin(), clean(Some(vec![house(1), house(5), house(9)]), 3)), Reason::ConfirmMismatch { marks: 2, notes: 0 });
    assert_eq!(b.ok(&admin(), clean(Some(vec![house(1), house(5), house(9)]), 2)), (2, 0));
    assert!(b.sheet("a1").marks[&house(5)].removed);
    assert_eq!(
        b.ok(&anna(), one("a1", 5, Status::Completed, NOW + 5 * 60 * 1000, "anna")),
        (0, 1),
        "the removal is later than what it removed, whatever the clocks say"
    );
    assert_eq!(b.ok(&anna(), one("a1", 1, Status::Later, NOW + 1, "anna")), (1, 0), "an edit made after the clean-up counts again");
    assert_eq!(b.ok(&admin(), clean(Some(vec![house(9)]), 0)), (0, 1), "nothing there, nothing to do");
    // (a Gebiet somebody is out in is not deleted)
    b.ok(&admin(), Body::RunEnd { id: LaufId::new("da-a1"), at: None });
    let rev = b.rev("a1");
    let removed = b.run(&admin(), Body::GebietRemove { id: gebiet("a1"), base_rev: rev });
    assert_eq!(removed.verdict, Verdict::Accepted { applied: 1, stale: 0, refused: vec![], orphans: Some(Counts { marks: 3, notes: 0 }) });
    assert_eq!(b.no(&anna(), one("a1", 7, Status::Completed, NOW, "anna")), Reason::Deleted);
    assert_eq!(b.ok(&admin(), clean(None, 3)), (3, 0));
    assert_eq!(b.sheet("a1").counts(), Counts::default());
}

#[test]
fn marks_handed_to_another_gebiet_keep_their_stamp_and_author() {
    let mut b = Bench::furnished();
    b.ok(&admin(), area("a3", Art::Austeilen, Some("nord"), None, square(2, 0), 0));
    b.ok(&lead(), run_start("l1", "a1"));
    b.ok(&anna(), marks("a1", vec![in_lauf("l1", mark(house(3), Status::Completed, stamp(NOW + 100, "anna")))]));
    b.ok(
        &anna(),
        Body::Note {
            note: NoteIn {
                id: NoteId::new("n1"),
                key: house(3),
                blatt: blatt("a1"),
                flag: None,
                text: "Klingel".into(),
                rev: stamp(NOW, "anna"),
                deleted: false,
                pin: None,
            },
        },
    );
    let hand = |from: &str, to: &str| Body::Move { from: gebiet(from), to: gebiet(to), keys: vec![house(3), house(9)] };
    assert_eq!(b.no(&anna(), hand("a1", "a3")), forbidden(Why::MissingCapability));
    assert_eq!(b.no(&admin(), hand("a1", "h1")), Reason::WrongArt);
    assert_eq!(b.no(&admin(), hand("a1", "a1")), Reason::BadValue);
    assert_eq!(b.ok(&admin(), hand("a1", "a3")), (2, 1), "the mark and the note on it; nothing was on the other key");
    let arrived = &b.sheet("a3").marks[&house(3)];
    assert_eq!((arrived.by.as_str(), &arrived.op, arrived.status), ("anna", &stamp(NOW + 100, "anna"), Status::Completed));
    assert_eq!(b.sheet("a3").notes[&NoteId::new("n1")].blatt, blatt("a3"));
    assert_eq!(b.sheet("a1").counts(), Counts::default());
    assert_eq!(b.world.laeufe[&LaufId::new("l1")].houses, 1, "the house still counts for the Lauf it was done in");
    assert_eq!(b.ok(&admin(), hand("a1", "a3")), (0, 2), "again: nothing left to hand over");
    b.ok(&anna(), run_start("l2", "a3"));
    b.ok(&anna(), marks("a3", vec![in_lauf("l2", mark(house(3), Status::Open, stamp(NOW + 200, "anna")))]));
    assert_eq!(b.world.laeufe[&LaufId::new("l1")].houses, 0, "and no more when it is undone there");
}

/// Who may be in a Lauf (and tell the others so while marking): whoever may mark in its Gebiet, while it is under way; a closed one is its
/// opener's alone (FEATURES.md N5). The server asks before it tells the others, a device before it offers "Mitmachen".
#[test]
fn who_may_be_in_a_lauf() {
    use fm_domain::{judge::may_join, Ctx, Join};
    let mut b = Bench::furnished();
    b.ok(&lead(), run_start("l1", "a1"));
    let may = |b: &Bench, who: &fm_domain::Caller, id: &str| {
        may_join(&b.world, &Ctx::new(&b.frame.org, &b.frame.aktion, who, &b.world, b.now, &b.frame.limits), &LaufId::new(id))
    };
    assert_eq!(may(&b, &anna(), "l1"), Ok(()), "a member of the Gruppe");
    assert_eq!(may(&b, &lead(), "l1"), Ok(()));
    assert_eq!(may(&b, &ben(), "l1"), Err(forbidden(Why::OutOfScope)), "a member of another Gruppe");
    assert_eq!(may(&b, &viewer(), "l1"), Err(forbidden(Why::MissingCapability)), "who only looks is not out");
    assert_eq!(may(&b, &anna(), "l9"), Err(Reason::NotFound));
    // private: the opener's alone
    b.ok(&lead(), Body::RunUpdate { id: LaufId::new("l1"), persons: None, join: Some(Join::Privat), paused: None, at: None });
    assert_eq!(may(&b, &anna(), "l1"), Err(Reason::NotFound));
    assert_eq!(may(&b, &lead(), "l1"), Ok(()));
    // ended: nobody
    b.ok(&lead(), Body::RunEnd { id: LaufId::new("l1"), at: None });
    assert_eq!(may(&b, &lead(), "l1"), Err(Reason::RunEnded));
}

/// A Lauf is the work of the group: its members start one in their own Gebiet, not in another Gruppe's (owner, 2026-11-29).
#[test]
fn a_member_starts_a_lauf_in_the_own_gruppe_only() {
    let mut b = Bench::furnished();
    assert_eq!(b.ok(&anna(), run_start("l1", "a1")), (1, 0));
    assert_eq!(b.no(&anna(), run_start("l2", "a2")), forbidden(Why::OutOfScope));
    assert_eq!(b.ok(&ben(), run_start("l2", "a2")), (1, 0));
}
