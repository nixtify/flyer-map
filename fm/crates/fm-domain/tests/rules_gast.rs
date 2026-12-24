//! Guests of a Lauf: in by its link, while it is under way, where it is, and nowhere else.
mod support;

use fm_domain::{judge, Body, Caller, Ctx, Join, LaufId, Reason, Status, Why};
use fm_rights::{AktionId, Capability, Grant, Role, Scope};
use support::*;

fn one(g: &str, wall: u64) -> Body {
    marks(g, vec![mark(house(1), Status::Completed, stamp(wall, "gast"))])
}
fn update(join: Option<Join>) -> Body {
    Body::RunUpdate { id: LaufId::new("l1"), persons: None, join, paused: None, at: None }
}
fn end() -> Body {
    Body::RunEnd { id: LaufId::new("l1"), at: None }
}

/// With a Lauf `l1` in `a1` that is open by its link.
fn with_lauf() -> Bench {
    let mut b = Bench::furnished();
    b.ok(&anna(), link_lauf("l1", "a1"));
    b
}

fn lets_in(b: &Bench, who: &Caller) -> Result<Grant, Reason> {
    let limits = b.frame.limits.clone();
    let cx = Ctx::new(&b.frame.org, &b.frame.aktion, who, &b.world, b.now, &limits);
    judge::guest(&b.world, &cx, &LaufId::new("l1"))
}

#[test]
fn a_guest_marks_where_the_lauf_is_and_nowhere_else() {
    let mut b = with_lauf();
    let gast = guest("gast", &["l1"]);
    assert_eq!(b.ok(&gast, one("a1", NOW)), (1, 0));
    assert_eq!(b.no(&gast, one("a2", NOW)), Reason::NotFound, "of other Gebiete they do not learn");
    b.ok(&admin(), collected_by(area("a1", fm_domain::Art::Austeilen, Some("nord"), None, square(0, 0), 1), "sued"));
    assert!(matches!(b.no(&gast, one("a1!e", NOW)), Reason::Forbidden { .. }), "nor work in the other task of the same Gebiet");
    for body in [end(), update(Some(Join::Team)), run_start("l2", "a1")] {
        assert_eq!(b.no(&gast, body), Reason::Forbidden { why: Why::MissingCapability });
    }
}

#[test]
fn the_access_ends_with_the_lauf_and_is_there_again_when_it_goes_on() {
    let mut b = with_lauf();
    let gast = guest("gast", &["l1"]);
    let ended = b.run(&anna(), end());
    assert!(ended.rights_moved);
    assert_eq!(b.no(&gast, one("a1", NOW)), Reason::Forbidden { why: Why::NoGrant });
    b.now += 60_000;
    assert!(b.run(&anna(), Body::RunResume { id: LaufId::new("l1"), at: None }).rights_moved);
    assert_eq!(b.ok(&gast, one("a1", NOW + 1)), (1, 0));
    assert!(!b.run(&anna(), update(Some(Join::Team))).rights_moved, "nobody new comes in, who is there stays");
    assert_eq!(b.ok(&gast, one("a1", NOW + 2)), (1, 0));
    assert!(b.run(&anna(), update(Some(Join::Closed))).rights_moved);
    assert_eq!(b.no(&gast, one("a1", NOW + 3)), Reason::Forbidden { why: Why::NoGrant }, "closed: its opener's alone");
}

#[test]
fn who_may_start_a_lauf_there_lets_guests_into_one_that_is_open_by_link() {
    let mut b = with_lauf();
    let given = lets_in(&b, &anna()).expect("anna works there");
    assert_eq!((given.role, given.minus.len(), given.not_after), (Role::Guest, 0, Some(b.now + fm_rights::GUEST_MS)));
    assert!(lets_in(&b, &lead()).is_ok() && lets_in(&b, &admin()).is_ok());
    assert_eq!(lets_in(&b, &ben()), Err(Reason::Forbidden { why: Why::OutOfScope }));
    assert_eq!(lets_in(&b, &viewer()), Err(Reason::Forbidden { why: Why::MissingCapability }));
    assert_eq!(lets_in(&b, &guest("gast", &["l1"])), Err(Reason::Forbidden { why: Why::MissingCapability }));
    let mut short = anna();
    short.access.grants[0].minus.push(Capability::WriteMessages);
    assert_eq!(lets_in(&b, &short).expect("still").minus, [Capability::WriteMessages]);
    b.ok(&anna(), update(Some(Join::Team)));
    assert_eq!(lets_in(&b, &anna()), Err(Reason::Forbidden { why: Why::NoGrant }), "not by link any more");
    b.ok(&anna(), update(Some(Join::Link)));
    b.ok(&anna(), end());
    assert_eq!(lets_in(&b, &anna()), Err(Reason::RunEnded));
}

/// Two Läufe in the same Gebiet: the link of one is no way into the other, whoever that is open to.
#[test]
fn a_guest_is_in_the_own_lauf_and_in_no_other_of_the_same_gebiet() {
    let mut b = with_lauf();
    b.ok(&anna(), run_start("l2", "a1"));
    let gast = guest("gast", &["l1"]);
    let joins = |b: &Bench, who: &Caller, id: &str| {
        let limits = b.frame.limits.clone();
        judge::may_join(&b.world, &Ctx::new(&b.frame.org, &b.frame.aktion, who, &b.world, b.now, &limits), &LaufId::new(id)).is_ok()
    };
    assert_eq!((joins(&b, &gast, "l1"), joins(&b, &gast, "l2")), (true, false));
    let mut both = gast.clone();
    both.access.grants.extend(anna().access.grants);
    assert!(joins(&b, &both, "l2"), "who works there anyway is not only a guest");
    // a mark that claims the other Lauf counts, but not for it
    let claim = |id: &str, n: usize| {
        let mark = fm_domain::MarkIn { lauf: Some(LaufId::new(id)), ..mark(house(n), Status::Completed, stamp(NOW + n as u64, "gast")) };
        marks("a1", vec![mark])
    };
    b.ok(&gast, claim("l2", 1));
    b.ok(&gast, claim("l1", 2));
    let houses = |id: &str| b.world.laeufe[&LaufId::new(id)].houses;
    assert_eq!((houses("l1"), houses("l2")), (1, 0));
}

/// The id of a Lauf says nothing without its Aktion.
#[test]
fn a_guest_of_another_aktion_is_no_guest_here() {
    let mut b = with_lauf();
    let mut gast = viewer();
    let foreign = Scope::Lauf { org: b.frame.org.clone(), aktion: AktionId::new("elsewhere"), lauf: LaufId::new("l1") };
    gast.access.grants = vec![Grant::new(Role::Guest, foreign)];
    assert!(matches!(b.no(&gast, one("a1", NOW)), Reason::Forbidden { .. }));
    let limits = b.frame.limits.clone();
    let cx = Ctx::new(&b.frame.org, &b.frame.aktion, &gast, &b.world, b.now, &limits);
    assert!(!cx.meets(Some(&LaufId::new("l1"))) && !cx.joined(&gast, &LaufId::new("l1")));
}
