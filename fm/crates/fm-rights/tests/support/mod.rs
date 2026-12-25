//! Places, things and chance for the tests of the rights.
#![allow(dead_code)]
use fm_rights::*;

pub fn org() -> OrgId {
    OrgId::new("org")
}
pub fn aktion(n: &str) -> AktionId {
    AktionId::new(n)
}
pub fn gruppe(n: &str) -> GruppeId {
    GruppeId::new(n)
}
pub fn gebiet(n: &str) -> GebietId {
    GebietId::new(n)
}
pub fn at_org() -> Scope {
    Scope::Organisation { org: org() }
}
pub fn at_aktion(a: &str) -> Scope {
    Scope::Aktion { org: org(), aktion: aktion(a) }
}
pub fn at_gruppe(a: &str, g: &str) -> Scope {
    Scope::Gruppe { org: org(), aktion: aktion(a), gruppe: gruppe(g) }
}
pub fn at_gebiet(a: &str, x: &str) -> Scope {
    Scope::Gebiet { org: org(), aktion: aktion(a), gebiet: gebiet(x) }
}
pub fn at_lauf(a: &str, l: &str) -> Scope {
    Scope::Lauf { org: org(), aktion: aktion(a), lauf: LaufId::new(l) }
}
pub fn set(grants: Vec<Grant>) -> AccessSet {
    AccessSet::new(grants)
}
/// A Gebiet that Gruppe `g` distributes in.
pub fn verteil(a: &str, x: &str, g: &str) -> Resource {
    Resource::gebiet(&org(), &aktion(a), &gebiet(x), Aufgabe::Verteilen, Some(&gruppe(g)))
}
pub fn abhol(a: &str, x: &str) -> Resource {
    Resource::gebiet(&org(), &aktion(a), &gebiet(x), Aufgabe::Einsammeln, None)
}
pub const NOW: u64 = 1_000;

pub struct Lcg(pub u64);
impl Lcg {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    pub fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.next() as usize % items.len()].clone()
    }
}

pub fn random_scope(r: &mut Lcg) -> Scope {
    let a = r.pick(&["a1", "a2"]);
    match r.next() % 5 {
        0 => at_org(),
        1 => at_aktion(a),
        2 => at_gruppe(a, r.pick(&["g1", "g2", "g3"])),
        3 => at_gebiet(a, r.pick(&["x1", "x2", "x3"])),
        _ => at_lauf(a, r.pick(&["l1", "l2"])),
    }
}

pub fn random_grant(r: &mut Lcg) -> Grant {
    let scope = random_scope(r);
    let roles: Vec<Role> = Role::ALL.iter().copied().filter(|role| role.fits(&scope)).collect();
    let mut g = Grant::new(r.pick(&roles), scope);
    if g.role != Role::Owner && r.next().is_multiple_of(3) {
        g.plus.push(r.pick(&Capability::ALL));
        g.minus.push(r.pick(&Capability::ALL));
    }
    if g.role != Role::Owner && r.next().is_multiple_of(4) {
        g.until(r.next() % 3_000)
    } else {
        g
    }
}

pub fn random_resource(r: &mut Lcg) -> Resource {
    let a = aktion(r.pick(&["a1", "a2"]));
    let resource = match r.next() % 4 {
        0 => Resource::aktion(&org(), &a),
        1 => Resource::gruppe(&org(), &a, &gruppe(r.pick(&["g1", "g2", "g3"]))),
        2 => Resource::gebiet(&org(), &a, &gebiet(r.pick(&["x1", "x2", "x3"])), Aufgabe::Verteilen, Some(&gruppe(r.pick(&["g1", "g2", "g3"])))),
        _ => Resource::gebiet(&org(), &a, &gebiet(r.pick(&["x1", "x2", "x3"])), Aufgabe::Einsammeln, None),
    };
    let lauf = r.pick(&["l1", "l2", "none"]);
    let laeufe = if resource.gebiet.is_some() { vec![LaufId::new(lauf)] } else { Vec::new() };
    Resource { laeufe, ..resource }
}

pub const ACTIONS: [Action; 19] = [
    Action::Enter,
    Action::Outline,
    Action::Overview,
    Action::Read,
    Action::Mark,
    Action::Annotate,
    Action::DrawArea,
    Action::ManageGroup,
    Action::StartRun,
    Action::Collect,
    Action::ManageAktion,
    Action::ManagePeople,
    Action::ManageSecurity,
    Action::WriteMessages,
    Action::SetMarkers,
    Action::SeeLocations,
    Action::CountPersons,
    Action::LetIn,
    Action::EditEnded,
];
