//! The whole matrix: every role at every place it fits, asked for every action in both tasks, against a table written out by hand. And for each
//! of those: with every single capability switched off, switched on, after its end, and at every other place.
mod support;

use fm_rights::{decide, Action, Aufgabe, Capability, Grant, LaufId, Resource, Role, Scope};
use support::*;

const VERTEILEN: Aufgabe = Aufgabe::Verteilen;
const EINSAMMELN: Aufgabe = Aufgabe::Einsammeln;

/// One letter for each action that asks for a capability.
const LETTERS: [(char, Action); 18] = [
    ('r', Action::Read),
    ('t', Action::ReadNotes),
    ('m', Action::Mark),
    ('a', Action::Annotate),
    ('d', Action::DrawArea),
    ('g', Action::ManageGroup),
    ('l', Action::StartRun),
    ('c', Action::Collect),
    ('A', Action::ManageAktion),
    ('P', Action::ManagePeople),
    ('S', Action::ManageSecurity),
    ('w', Action::WriteMessages),
    ('k', Action::SetMarkers),
    ('o', Action::SeeLocations),
    ('n', Action::CountPersons),
    ('i', Action::LetIn),
    ('e', Action::EditEnded),
    ('z', Action::Sonderaenderung),
];

/// Role, place, what is allowed on a Gebiet there where it is distributed, and where it is collected.
fn table() -> Vec<(Role, Scope, &'static str, &'static str)> {
    let (aktion, gruppe, gebiet) = (at_aktion("a1"), at_gruppe("a1", "g1"), at_gebiet("a1", "x1"));
    vec![
        (Role::Owner, at_org(), "rtmadglcAPSwkoniez", "rtmadglcAPSwkoniez"),
        (Role::Admin, at_org(), "rtmadglcAPwkoniez", "rtmadglcAPwkoniez"),
        (Role::Admin, aktion.clone(), "rtmadglcAPwkoniez", "rtmadglcAPwkoniez"),
        (Role::Lead, gruppe.clone(), "rtmadglcPwkoniez", "rtmadglcPwkoniez"),
        (Role::Member, gruppe.clone(), "rtmalcwkoni", "rtmalcwkoni"),
        (Role::Member, gebiet.clone(), "rtmalcwkoni", ""),
        (Role::Helper, aktion.clone(), "", "rc"),
        (Role::Helper, gebiet.clone(), "", "rtmacwkon"),
        (Role::Viewer, at_org(), "r", "r"),
        (Role::Viewer, aktion, "r", "r"),
        (Role::Viewer, gruppe, "r", "r"),
        (Role::Viewer, gebiet, "r", "r"),
        (Role::Guest, at_lauf("a1", "l1"), "rtmawko", "rtmawko"),
    ]
}

/// The Gebiet `x1` of the Gruppe `g1`, in one task, with the Lauf `l1` in it.
fn here(aufgabe: Aufgabe) -> Resource {
    let gebiet = Resource::gebiet(&org(), &aktion("a1"), &gebiet("x1"), aufgabe, Some(&gruppe("g1")));
    Resource { laeufe: vec![LaufId::new("l1")], ..gebiet }
}

fn may(grant: &Grant, now: u64, action: Action, resource: &Resource) -> bool {
    decide(&set(vec![grant.clone()]), now, action, resource).is_allowed()
}

#[test]
fn the_table_names_every_role_at_every_place_it_fits() {
    let places = [at_org(), at_aktion("a1"), at_gruppe("a1", "g1"), at_gebiet("a1", "x1"), at_lauf("a1", "l1")];
    let fitting = places.iter().flat_map(|scope| Role::ALL.into_iter().filter(|role| role.fits(scope)).map(move |role| (role, scope.clone())));
    let mut missing: Vec<_> = fitting.collect();
    missing.retain(|(role, scope)| !table().iter().any(|(r, s, ..)| r == role && s == scope));
    assert!(missing.is_empty(), "{missing:?}");
    let asked: Vec<_> = LETTERS.iter().filter_map(|(_, action)| action.capability()).collect();
    assert!(Capability::ALL.iter().all(|c| asked.contains(c)), "every capability is asked for by an action: {asked:?}");
}

#[test]
fn every_role_may_what_the_table_says_and_nothing_else() {
    for (role, scope, verteilen, einsammeln) in table() {
        let grant = Grant::new(role, scope.clone());
        for (aufgabe, allowed) in [(VERTEILEN, verteilen), (EINSAMMELN, einsammeln)] {
            for (letter, action) in LETTERS {
                assert_eq!(may(&grant, NOW, action, &here(aufgabe)), allowed.contains(letter), "{role:?} at {scope:?}: {action:?} in {aufgabe:?}");
            }
        }
    }
}

#[test]
fn single_capabilities_are_switched_for_one_person() {
    for (role, scope, verteilen, einsammeln) in table() {
        for capability in Capability::ALL {
            let plain = Grant::new(role, scope.clone());
            let less = Grant { minus: vec![capability], ..plain.clone() };
            let more = Grant { plus: vec![capability], ..plain.clone() };
            for (aufgabe, allowed) in [(VERTEILEN, verteilen), (EINSAMMELN, einsammeln)] {
                for (letter, action) in LETTERS {
                    let (this, has) = (action.capability() == Some(capability), allowed.contains(letter));
                    let asked = format!("{role:?} at {scope:?}, {capability:?} switched: {action:?} in {aufgabe:?}");
                    assert_eq!(may(&less, NOW, action, &here(aufgabe)), has && !this, "off: {asked}");
                    // (what is added does not make a role work in the other task)
                    assert_eq!(may(&more, NOW, action, &here(aufgabe)), has || (this && role.works_in(aufgabe, &scope)), "on: {asked}");
                }
            }
        }
    }
}

#[test]
fn nothing_is_allowed_after_the_end_nor_at_another_place() {
    let elsewhere = [
        Resource::gebiet(&org(), &aktion("a2"), &gebiet("x1"), VERTEILEN, Some(&gruppe("g1"))),
        Resource::gebiet(&org(), &aktion("a2"), &gebiet("x1"), EINSAMMELN, Some(&gruppe("g1"))),
        Resource::gebiet(&org(), &aktion("a1"), &gebiet("x2"), VERTEILEN, Some(&gruppe("g2"))),
        Resource::gebiet(&org(), &aktion("a1"), &gebiet("x2"), EINSAMMELN, None),
    ];
    for (role, scope, ..) in table() {
        let all = Grant { plus: Capability::ALL.to_vec(), ..Grant::new(role, scope.clone()) };
        for (_, action) in LETTERS {
            for aufgabe in [VERTEILEN, EINSAMMELN] {
                assert!(!may(&all.clone().until(NOW), NOW, action, &here(aufgabe)), "{role:?} at {scope:?} after its end: {action:?}");
            }
            for resource in &elsewhere {
                let inside = scope.aktion().is_none_or(|a| resource.aktion.as_ref() == Some(a)) && scope.depth() < 2;
                // (what no Gruppe collects in is open to every Gruppe of the Aktion, to be taken over)
                let open = action == Action::Collect && scope == at_gruppe("a1", "g1") && *resource == elsewhere[3];
                assert_eq!(may(&all, NOW, action, resource) && !inside, open, "{role:?} at {scope:?}: {action:?} on {resource:?}");
            }
        }
    }
}
