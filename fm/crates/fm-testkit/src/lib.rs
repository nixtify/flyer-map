//! For tests only: the people of a small Aktion (one of every role), places to draw Gebiete at, short ways to say common commands, and a random
//! source with a fixed sequence, so that a failure can be repeated.
use fm_domain::{
    clock::{encode_clock, ClockState},
    AktionId, Art, BlattId, Body, Caller, CollectIn, Command, CommandId, FertigIn, GebietId, GebietIn, GruppeId, GruppeIn, Join, Key, LaufId, LaufIn, MarkIn,
    OpId, OrgId, Status,
};
use fm_rights::{AccessSet, Grant, Role, Scope};

mod random;
pub use random::{crowd, held_in, random_body, Rng};

pub const NOW: u64 = 1_800_000_000_000;

pub fn org() -> OrgId {
    OrgId::new("org")
}
pub fn aktion() -> AktionId {
    AktionId::new("wahl")
}
pub fn gruppe(id: &str) -> GruppeId {
    GruppeId::new(id)
}
/// A sheet by its name: `a1` is the one of the task a1 was drawn for, `a1!e` the one for collecting in it.
pub fn blatt(name: &str) -> BlattId {
    BlattId::from(name.to_string())
}
pub fn gebiet(id: &str) -> GebietId {
    GebietId::new(id)
}
pub fn house(n: usize) -> Key {
    Key::house(&format!("w{n}"))
}
pub fn stamp(wall: u64, node: &str) -> OpId {
    encode_clock(&ClockState { wall, counter: 0, node: node.to_string() })
}

fn person(name: &str, role: Role, scope: Scope) -> Caller {
    Caller::new(name, AccessSet::new(vec![Grant::new(role, scope)]))
}
fn in_aktion() -> Scope {
    Scope::Aktion { org: org(), aktion: aktion() }
}
fn in_gruppe(id: &str) -> Scope {
    Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe(id) }
}
pub fn admin() -> Caller {
    person("admin", Role::Admin, in_aktion())
}
/// Leads the Gruppe `nord`.
pub fn lead() -> Caller {
    person("lea", Role::Lead, in_gruppe("nord"))
}
/// Member of the Gruppe `nord`.
pub fn anna() -> Caller {
    person("anna", Role::Member, in_gruppe("nord"))
}
/// Member of the Gruppe `sued`.
pub fn ben() -> Caller {
    person("ben", Role::Member, in_gruppe("sued"))
}
pub fn helper(name: &str) -> Caller {
    person(name, Role::Helper, in_aktion())
}
pub fn viewer() -> Caller {
    person("vera", Role::Viewer, in_aktion())
}
/// Joined these Läufe by their links.
pub fn guest(name: &str, laeufe: &[&str]) -> Caller {
    let of = |id: &&str| Grant::new(Role::Guest, Scope::Lauf { org: org(), aktion: aktion(), lauf: LaufId::new(*id) });
    Caller::new(name, AccessSet::new(laeufe.iter().map(of).collect()))
}
/// Runs another Aktion of the same Organisation.
pub fn stranger() -> Caller {
    person("fremd", Role::Admin, Scope::Aktion { org: org(), aktion: AktionId::new("andere") })
}

/// A square of about 0.7 km by 1.1 km at a place on a grid with gaps, so that squares at different places never touch.
pub fn square(col: u32, row: u32) -> Vec<[f64; 2]> {
    let (x, y) = (13.0 + 0.02 * f64::from(col), 51.0 + 0.02 * f64::from(row));
    vec![[x, y], [x + 0.01, y], [x + 0.01, y + 0.01], [x, y + 0.01], [x, y]]
}
/// A small square well inside `square(col, row)`; `part` 0 to 3 are four that do not touch each other.
pub fn inner(col: u32, row: u32, part: u32) -> Vec<[f64; 2]> {
    let (x, y) = (13.0 + 0.02 * f64::from(col) + 0.001 + 0.005 * f64::from(part % 2), 51.0 + 0.02 * f64::from(row) + 0.001 + 0.005 * f64::from(part / 2));
    vec![[x, y], [x + 0.003, y], [x + 0.003, y + 0.003], [x, y + 0.003], [x, y]]
}

pub fn new_gruppe(id: &str) -> Body {
    Body::Gruppe { gruppe: GruppeIn { id: gruppe(id), name: id.to_uppercase(), color: 1, size: None, schalter: None, base_rev: 0 } }
}
pub fn area(id: &str, art: Art, group: Option<&str>, parent: Option<&str>, ring: Vec<[f64; 2]>, base_rev: u64) -> Body {
    Body::Gebiet {
        gebiet: GebietIn {
            id: gebiet(id),
            art,
            gruppe: group.map(gruppe),
            einsammeln: None,
            parent: parent.map(gebiet),
            name: format!("Gebiet {id}"),
            ring,
            base_rev,
        },
    }
}
/// The same area, given to a Gruppe for collecting too.
pub fn collected_by(body: Body, group: &str) -> Body {
    let Body::Gebiet { gebiet } = body else { panic!("only a Gebiet is given to a Gruppe") };
    Body::Gebiet { gebiet: GebietIn { einsammeln: Some(gruppe(group)), ..gebiet } }
}
pub fn mark(key: Key, status: Status, op: OpId) -> MarkIn {
    MarkIn { key, status, op, lauf: None, nachtrag: false }
}
/// The same edit, made while out with a Lauf.
pub fn in_lauf(id: &str, mark: MarkIn) -> MarkIn {
    MarkIn { lauf: Some(LaufId::new(id)), ..mark }
}
/// Marks in a sheet. Those of a Gebiet that is distributed in belong to a Lauf: where a mark names none, to the one of the furniture ([`out_in`]).
pub fn marks(g: &str, marks: Vec<MarkIn>) -> Body {
    let named = |m: MarkIn| MarkIn { lauf: m.lauf.or_else(|| out_in(g)), ..m };
    Body::Marks { blatt: blatt(g), marks: marks.into_iter().map(named).collect() }
}
/// The Lauf that is under way in `a1` or `a2` from the start.
pub fn out_in(g: &str) -> Option<LaufId> {
    ["a1", "a2"].contains(&g).then(|| LaufId::new(format!("da-{g}")))
}
pub fn run_start(id: &str, g: &str) -> Body {
    Body::RunStart { run: LaufIn { id: LaufId::new(id), blatt: blatt(g), persons: 3, join: Join::Team, sonder: false, at: None } }
}
/// Take a Gebiet over to collect in it, with the Lauf `id` if none is under way there.
pub fn collect(id: &str, g: &str) -> Body {
    Body::Collect(CollectIn { gebiet: gebiet(g), lauf: LaufId::new(id), persons: 1, at: None })
}
pub fn release(g: &str) -> Body {
    Body::Release { gebiet: gebiet(g), at: None }
}
/// A sheet is done as a whole, or that is taken back.
pub fn fertig(g: &str, fertig: bool) -> Body {
    Body::Fertig(FertigIn { blatt: blatt(g), fertig, at: None, geschaetzt: 0 })
}

/// A command with the given id.
pub fn command(cid: &str, body: Body) -> Command {
    Command { cid: CommandId::new(cid), body }
}

/// The commands that furnish the small Aktion most tests start from: two Gruppen, `a1` (Austeilen, nord), `a2` (Austeilen, sued), `h` (Abholen, a
/// main area) with the sub-areas `h1` and `h2`, and a Lauf of its Gruppe under way in `a1` and in `a2` ([`out_in`]). To be sent by the admin.
pub fn furniture() -> Vec<Body> {
    vec![
        new_gruppe("nord"),
        new_gruppe("sued"),
        area("a1", Art::Austeilen, Some("nord"), None, square(0, 0), 0),
        area("a2", Art::Austeilen, Some("sued"), None, square(1, 0), 0),
        area("h", Art::Abholen, None, None, square(0, 2), 0),
        area("h1", Art::Abholen, None, Some("h"), inner(0, 2, 0), 0),
        area("h2", Art::Abholen, None, Some("h"), inner(0, 2, 1), 0),
        run_start("da-a1", "a1"),
        run_start("da-a2", "a2"),
    ]
}
