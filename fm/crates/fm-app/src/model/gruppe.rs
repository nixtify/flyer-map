//! A Gruppe as its page shows it: who is in it, since when they are away, what its Members may do, and its link. What is allowed is not decided here.
use crate::{model::bilanz::Moment, text::t};
use fm_domain::{Gruppe, GruppeId};
use fm_protocol::{Invite, Person};
use fm_rights::{Capability, Grant, Role};
use std::collections::BTreeMap;

const DAY_MS: u64 = 24 * 3_600_000;

/// Is this right one in this Gruppe itself (not in the whole Aktion, and not in one Gebiet or Lauf)?
pub fn is_in(grant: &Grant, id: &GruppeId) -> bool {
    matches!(&grant.scope, fm_rights::Scope::Gruppe { gruppe, .. } if gruppe == id)
}

/// The people of a Gruppe: who leads it first, then by name.
pub fn people_in(all: &[Person], id: &GruppeId) -> Vec<Person> {
    let mut v: Vec<Person> = all.iter().filter(|p| p.grants.iter().any(|g| is_in(g, id))).cloned().collect();
    v.sort_by_cached_key(|p| (role_in(p, id), p.name.to_lowercase(), p.principal.clone()));
    v
}

/// The strongest role somebody has in it.
pub fn role_in(person: &Person, id: &GruppeId) -> Option<Role> {
    person.grants.iter().filter(|g| is_in(g, id)).map(|g| g.role).min()
}

/// The link of a Gruppe: the open invitation for Members of it. One whose code this device knows goes first, then the one that holds longest.
pub fn link_of(invites: &[Invite], id: &GruppeId, now: u64) -> Option<Invite> {
    let into = |i: &&Invite| i.role == Role::Member && i.not_after > now && matches!(&i.scope, fm_rights::Scope::Gruppe { gruppe, .. } if gruppe == id);
    invites.iter().filter(into).max_by_key(|i| (!i.code.is_empty(), i.not_after)).cloned()
}

/// Its switches as they stand, all of them.
pub fn switches(gruppe: &Gruppe) -> Vec<(Capability, bool)> {
    Capability::OF_A_TEAM.map(|c| (c, gruppe.lets_members(c))).to_vec()
}

/// All of them with one turned.
pub fn turned(gruppe: &Gruppe, capability: Capability, on: bool) -> BTreeMap<Capability, bool> {
    switches(gruppe).into_iter().map(|(c, was)| (c, if c == capability { on } else { was })).collect()
}

/// "heute, 14 Uhr", "gestern, 18 Uhr", "12.12.": the directory knows it to the hour.
pub fn last_seen(at: u64, now: u64, moment: impl Fn(u64) -> Moment) -> String {
    let (seen, day) = (moment(at), |ms| moment(ms).tag());
    if seen.tag() == day(now) && now.saturating_sub(at) < 2 * DAY_MS {
        t().gruppe_heute(seen.hour)
    } else if seen.tag() == day(now.saturating_sub(DAY_MS)) && now.saturating_sub(at) < 3 * DAY_MS {
        t().gruppe_gestern(seen.hour)
    } else {
        seen.tag()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_rights::{AktionId, OrgId, Scope};

    fn at(ms: u64) -> Moment {
        Moment { year: 2026, month: 12, day: 1 + (ms / DAY_MS) as u32, hour: (ms % DAY_MS / 3_600_000) as u32, minute: 0 }
    }
    fn gruppe(id: &str) -> Scope {
        Scope::Gruppe { org: OrgId::new("o"), aktion: AktionId::new("a"), gruppe: GruppeId::new(id) }
    }

    #[test]
    fn when_somebody_was_last_here() {
        let now = 9 * DAY_MS + 10 * 3_600_000;
        let said = [now, now - 3 * 3_600_000, now - 11 * 3_600_000, now - 34 * 3_600_000, now - 35 * 3_600_000, 0].map(|ms| last_seen(ms, now, at));
        assert_eq!(said, ["heute, 10 Uhr", "heute, 7 Uhr", "gestern, 23 Uhr", "gestern, 0 Uhr", "8.12.", "1.12."]);
    }

    #[test]
    fn its_people_are_those_with_a_right_in_it() {
        let person = |name: &str, grants: Vec<Grant>| Person { principal: name.into(), name: name.into(), grants, last_seen: None };
        let whole = Scope::Aktion { org: OrgId::new("o"), aktion: AktionId::new("a") };
        let all = [
            person("Zoe", vec![Grant::new(Role::Member, gruppe("n"))]),
            person("Mio", vec![Grant::new(Role::Member, gruppe("n")), Grant::new(Role::Lead, gruppe("n"))]),
            person("Ben", vec![Grant::new(Role::Member, gruppe("s"))]),
            person("Ada", vec![Grant::new(Role::Admin, whole)]),
            person("anna", vec![Grant::new(Role::Member, gruppe("n"))]),
        ];
        let names: Vec<_> = people_in(&all, &GruppeId::new("n")).into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Mio", "anna", "Zoe"]);
    }

    #[test]
    fn its_link_is_one_for_members_that_can_be_shown() {
        let invite = |id: &str, role, scope, code: &str, not_after| Invite {
            id: id.into(),
            code: code.into(),
            role,
            scope,
            not_after,
            by: "x".into(),
            label: String::new(),
        };
        let member = Role::Member;
        let mut all =
            vec![invite("lead", Role::Lead, gruppe("n"), "C", 99), invite("other", member, gruppe("s"), "C", 99), invite("old", member, gruppe("n"), "C", 5)];
        let link = |all: &[Invite]| link_of(all, &GruppeId::new("n"), 10).map(|i| i.id);
        assert_eq!(link(&all), None);
        all.push(invite("elsewhere", member, gruppe("n"), "", 50));
        assert_eq!(link(&all).as_deref(), Some("elsewhere"));
        all.push(invite("here", member, gruppe("n"), "C", 20));
        assert_eq!(link(&all).as_deref(), Some("here"));
    }

    #[test]
    fn turning_one_switch_leaves_the_others() {
        let mut g = Gruppe { id: GruppeId::new("n"), name: "Nord".into(), color: 0, size: None, schalter: BTreeMap::new(), rev: 1 };
        assert_eq!(switches(&g).iter().filter(|(_, on)| *on).count(), 5, "all but correcting ended Läufe");
        g.schalter = turned(&g, Capability::Mark, false);
        g.schalter = turned(&g, Capability::EditEnded, true);
        let on = |c| switches(&g).contains(&(c, true));
        assert!(!on(Capability::Mark) && on(Capability::EditEnded) && on(Capability::StartRun));
    }
}
