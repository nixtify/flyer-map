//! The people of the try-out Aktion and its directory: who has which rights, and the invitations. The same rule decides as on the real
//! server: `fm_rights::may_grant`.
use crate::{aktion, org, Local};
use fm_domain::{Caller, GruppeId, Reason, Why};
use fm_protocol::{Invite, Offer, People, PeopleAsk, Person};
use fm_rights::{hand_out, may_grant, may_take, AccessSet, Action, Grant, Resource, Role, Scope};

/// As whom the app is tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Persona {
    /// Runs the Aktion: everything.
    Admin,
    /// Leads the Gruppe Nord.
    Lead,
    /// Works in the Gruppe Nord.
    Member,
    /// Looks only.
    Viewer,
    /// Collects: takes parts of a collecting area over (Abholen).
    Helper,
}

impl Persona {
    pub const ALL: [Persona; 5] = [Persona::Admin, Persona::Lead, Persona::Member, Persona::Helper, Persona::Viewer];

    pub fn principal(self) -> &'static str {
        match self {
            Persona::Admin => "p-kim",
            Persona::Lead => "p-lea",
            Persona::Member => "p-mio",
            Persona::Viewer => "p-vera",
            Persona::Helper => "p-jo",
        }
    }
}

pub(crate) fn in_aktion() -> Scope {
    Scope::Aktion { org: org(), aktion: aktion() }
}
pub(crate) fn in_gruppe(id: &str) -> Scope {
    Scope::Gruppe { org: org(), aktion: aktion(), gruppe: GruppeId::new(id) }
}

pub(crate) fn cast() -> Vec<Person> {
    let person = |principal: &str, name: &str, role: Role, scope: Scope| Person {
        principal: principal.into(),
        name: name.into(),
        grants: vec![Grant::new(role, scope)],
    };
    vec![
        person("p-kim", "Kim Albrecht", Role::Admin, in_aktion()),
        person("p-lea", "Lea Brandt", Role::Lead, in_gruppe("nord")),
        person("p-mio", "Mio Demir", Role::Member, in_gruppe("nord")),
        person("p-anna", "Anna Schmidt", Role::Member, in_gruppe("nord")),
        person("p-ben", "Ben Okafor", Role::Member, in_gruppe("sued")),
        person("p-suse", "Suse Lang", Role::Lead, in_gruppe("sued")),
        person("p-jo", "Jo Peters", Role::Helper, in_aktion()),
        person("p-vera", "Vera Yilmaz", Role::Viewer, in_aktion()),
    ]
}

pub(crate) fn caller_of(people: &[Person], principal: &str) -> Caller {
    let grants = people.iter().find(|p| p.principal == principal).map(|p| p.grants.clone()).unwrap_or_default();
    Caller::new(principal, AccessSet::new(grants))
}

/// The name of an invitation as the directory keeps it: trimmed, at most 60 characters.
fn name_of(label: &str) -> String {
    label.trim().chars().filter(|c| !c.is_control()).take(60).collect()
}

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

impl Local {
    fn manages(&self, scope: &Scope, now: u64) -> bool {
        fm_rights::decide(&self.me().access, now, Action::ManagePeople, &Resource::of_scope(scope)).is_allowed()
    }

    fn list(&self, now: u64) -> People {
        let people =
            self.people.iter().map(|p| Person { grants: p.grants.iter().filter(|g| self.manages(&g.scope, now)).cloned().collect(), ..p.clone() }).collect();
        People {
            people,
            invites: self.invites.iter().filter(|i| i.not_after > now && (i.by == self.me().principal || self.manages(&i.scope, now))).cloned().collect(),
        }
    }

    /// Make an invitation. (Nobody can join the try-out, so how many may is not kept.)
    pub fn invite(&mut self, offer: Offer, now: u64) -> Result<Invite, Reason> {
        let Offer { role, scope, label, valid_days, .. } = offer;
        if let Scope::Lauf { lauf, .. } = &scope {
            fm_domain::judge::guest(self.server.world(), &self.server.ctx(self.me(), now), lauf)?;
        } else if !may_grant(&self.me().access, now, role, &scope).is_allowed() {
            return Err(Reason::Forbidden { why: Why::MissingCapability });
        }
        let letters = fm_protocol::CODE_LETTERS.as_bytes();
        let code: String = (0..fm_protocol::CODE_LEN).map(|_| letters[self.roll(letters.len() as u64) as usize] as char).collect();
        let by = self.me().principal.clone();
        let invite = Invite { id: code.clone(), code, role, scope, not_after: now + u64::from(valid_days) * DAY_MS, by, label: name_of(&label) };
        self.invites.push(invite.clone());
        Ok(invite)
    }

    /// The Abhol-Link: the one there is, or the first, as the directory has it.
    pub fn abhollink(&mut self, now: u64) -> Result<Invite, Reason> {
        let given = hand_out(&self.me().access, now, Grant::new(Role::Helper, in_aktion()));
        if !given.is_ok_and(|g| g.not_after.is_none()) {
            return Err(Reason::Forbidden { why: Why::MissingCapability });
        }
        if let Some(there) = self.invites.iter().find(|i| Some(&i.id) == self.abhollink.as_ref() && i.not_after > now) {
            return Ok(there.clone());
        }
        let first = self.invite(Offer { role: Role::Helper, scope: in_aktion(), label: "Abhol-Link".into(), valid_days: 90, max_uses: 10_000 }, now)?;
        self.abhollink = Some(first.id.clone());
        Ok(first)
    }

    /// What the device asks about the people of the Aktion. The answer is the list as it is afterwards, cut to what the caller may know.
    pub fn people(&mut self, ask: PeopleAsk, now: u64) -> Result<People, Reason> {
        let no = || Reason::Forbidden { why: Why::MissingCapability };
        match ask {
            PeopleAsk::List => {}
            PeopleAsk::Change { id, label, valid_days } => {
                let Some(at) = self.invites.iter().position(|i| i.id == id && i.not_after > now) else { return Err(Reason::NotFound) };
                if !self.manages(&self.invites[at].scope, now) {
                    return Err(no());
                }
                let invite = &mut self.invites[at];
                invite.label = name_of(&label);
                if let Some(days) = valid_days.filter(|d| (1..=365).contains(d)) {
                    invite.not_after = now + u64::from(days) * DAY_MS;
                }
            }
            PeopleAsk::Withdraw { id } => {
                let Some(at) = self.invites.iter().position(|i| i.id == id) else { return Err(Reason::NotFound) };
                if self.invites[at].by != self.me().principal && !self.manages(&self.invites[at].scope, now) {
                    return Err(no());
                }
                self.invites.remove(at);
            }
            PeopleAsk::Revoke { principal, grant } => {
                // whoever could hand the right out may take it away; nobody takes their own
                if principal == self.me().principal || !may_take(&self.me().access, now, &grant).is_allowed() {
                    return Err(no());
                }
                let Some(person) = self.people.iter_mut().find(|p| p.principal == principal) else { return Err(Reason::NotFound) };
                let before = person.grants.len();
                person.grants.retain(|g| *g != grant);
                if person.grants.len() == before {
                    return Err(Reason::NotFound);
                }
                // on the real server the edge closes the connections of somebody whose rights changed; the others here have none of their own
                // will, they just stop working
                self.others.retain(|o| o.who.principal != principal);
            }
        }
        Ok(self.list(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_one_abhol_link_until_it_is_withdrawn() {
        let now = 1_800_000_000_000;
        let mut admin = Local::new(Persona::Admin, now);
        let first = admin.abhollink(now).unwrap();
        admin.people(PeopleAsk::Change { id: first.id.clone(), label: "Aushang".into(), valid_days: None }, now).unwrap();
        assert_eq!((admin.abhollink(now + 1).unwrap().code, first.role), (first.code.clone(), Role::Helper), "whatever it is called");
        admin.people(PeopleAsk::Withdraw { id: first.id }, now + 2).unwrap();
        assert_ne!(admin.abhollink(now + 3).unwrap().code, first.code);
        assert!(Local::new(Persona::Member, now).abhollink(now).is_err());
    }

    #[test]
    fn an_invitation_in_another_gruppe_is_not_the_leads_to_change() {
        let now = 1_800_000_000_000;
        let mut lead = Local::new(Persona::Lead, now);
        let sued = Scope::Gruppe { org: crate::org(), aktion: crate::aktion(), gruppe: fm_domain::GruppeId::new("sued") };
        lead.invites.push(Invite {
            id: "i1".into(),
            code: String::new(),
            role: Role::Member,
            scope: sued,
            not_after: now + 10,
            by: "p-kim".into(),
            label: "Süd".into(),
        });
        let asked = lead.people(PeopleAsk::Change { id: "i1".into(), label: "mein".into(), valid_days: None }, now);
        assert!(matches!(asked, Err(Reason::Forbidden { .. })), "{asked:?}");
        assert_eq!(lead.invites[0].label, "Süd");
    }
}
