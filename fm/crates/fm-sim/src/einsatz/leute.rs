//! Who is out that day, and what they find: fifty phones, eight Gruppen with two Gebiete each, two main areas to collect in, and a Lauf under way
//! for every Gruppe.
use fm_domain::{Art, Body, Caller, LaufId};
use fm_rights::{AccessSet, Grant, Role, Scope};
use fm_testkit::*;

pub const GRUPPEN: usize = 8;
/// Phones of a Gruppe: its lead, then three members (the first member of `g8` has the last two of them).
const JE_GRUPPE: usize = 4;
const HELPERS: usize = 8;
const GUESTS: usize = 6;

pub fn team(g: usize) -> String {
    format!("g{g}")
}
/// The Lauf a Gruppe is out with from the start, in the first of its two Gebiete.
pub fn lauf(g: usize) -> LaufId {
    LaufId::new(format!("t{g}"))
}
pub fn lead_of(g: usize) -> usize {
    (g - 1) * JE_GRUPPE
}
/// The `n`-th member of a Gruppe (1 to 3).
pub fn member_of(g: usize, n: usize) -> usize {
    lead_of(g) + n
}
pub fn helper_no(n: usize) -> usize {
    GRUPPEN * JE_GRUPPE + n
}
/// The guests: 0 to 2 are in the Lauf of `g1`, 3 to 5 in that of `g2`.
pub fn guest_no(n: usize) -> usize {
    helper_no(HELPERS) + n
}
pub fn admin_no(n: usize) -> usize {
    guest_no(GUESTS) + n
}

/// The Lauf the person of this phone goes out with in the morning.
pub fn out_with(p: usize) -> Option<LaufId> {
    match p {
        _ if p < helper_no(0) => Some(lauf(1 + p / JE_GRUPPE)),
        _ if (guest_no(0)..admin_no(0)).contains(&p) => Some(lauf(1 + (p - guest_no(0)) / 3)),
        _ => None,
    }
}

fn person(name: String, role: Role, scope: Scope) -> Caller {
    Caller::new(&name, AccessSet::new(vec![Grant::new(role, scope)]))
}

/// One person per phone; the order is what the functions above count on.
pub fn people() -> Vec<Caller> {
    let mut all = Vec::new();
    for g in 1..=GRUPPEN {
        let of = || Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe(&team(g)) };
        all.push(person(format!("lead{g}"), Role::Lead, of()));
        all.extend([1, 2, if g == GRUPPEN { 2 } else { 3 }].map(|n| person(format!("m{g}-{n}"), Role::Member, of())));
    }
    all.extend((0..HELPERS).map(|n| helper(&format!("hilfe{n}"))));
    all.extend((0..GUESTS).map(|n| guest(&format!("gast{n}"), &[lauf(1 + n / 3).0.as_str()])));
    all.extend([admin(), admin(), viewer(), viewer()]);
    all
}

/// Fifty phones in the small Aktion that [`Sim::new`](crate::Sim::new) furnishes: ten of each kind, so that they are in each other's way all the time.
pub fn storm() -> Vec<Caller> {
    let guests = |n: usize| guest(&format!("gast{n}"), &["l0", "l1", "l2", "l3", "l4", "l5"]);
    (0..10).flat_map(|n| [if n < 2 { admin() } else { helper(&format!("hilfe{n}")) }, lead(), anna(), ben(), guests(n)]).collect()
}

/// What the admin prepared: `g1a` and `g1b` of the Gruppe `g1` and so on (the first collected in by the next Gruppe), `h` and `k` with four sub-areas
/// each for the Helpers.
pub fn things() -> Vec<Body> {
    let mut all: Vec<Body> = (1..=GRUPPEN).map(|g| new_gruppe(&team(g))).collect();
    for g in 1..=GRUPPEN {
        let own = team(g);
        let ring = |row| square(g as u32, row);
        all.push(collected_by(area(&format!("{own}a"), Art::Austeilen, Some(&own), None, ring(0), 0), &team(g % GRUPPEN + 1)));
        all.push(area(&format!("{own}b"), Art::Austeilen, Some(&own), None, ring(1), 0));
        all.push(run_start(&lauf(g).0, &format!("{own}a")));
    }
    for (col, main) in ["h", "k"].into_iter().enumerate() {
        all.push(area(main, Art::Abholen, None, None, square(col as u32, 4), 0));
        all.extend((0..4).map(|n| area(&format!("{main}{n}"), Art::Abholen, None, Some(main), inner(col as u32, 4, n), 0)));
    }
    all
}
