//! Inviting (FEATURES.md P5): whom one can invite, where to, and how the choice is shown.
use fm_protocol::Offer;
use fm_rights::{Role, Scope};

/// How long a link can hold, in days; [`HOLDS`] is what it holds if nobody says otherwise.
pub const DAYS: [u32; 4] = [1, 3, 7, 28];
pub const HOLDS: u32 = 7;
/// How many may join with one link: it goes into the chat of a whole Gruppe.
pub const MANY: u32 = 100;
/// So many places are shown of a long list until somebody asks for all.
const FIRST: usize = 5;
/// From so many on a list has a search (design manifest §2).
pub const SEARCH_FROM: usize = 8;

/// Whom to invite. Who leads leads a Gruppe or the whole Aktion: the place says which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Members,
    Helpers,
    Leads,
    Viewers,
}

impl Who {
    pub const ALL: [Who; 4] = [Who::Members, Who::Helpers, Who::Leads, Who::Viewers];

    fn of(role: Role) -> Option<Who> {
        match role {
            Role::Member => Some(Who::Members),
            Role::Helper => Some(Who::Helpers),
            Role::Lead | Role::Admin => Some(Who::Leads),
            Role::Viewer => Some(Who::Viewers),
            Role::Owner | Role::Guest => None,
        }
    }
}

/// A place one can invite into, with the role people get there.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub who: Who,
    pub role: Role,
    pub scope: Scope,
    /// The name of the Gruppe; `None` is the whole Aktion.
    pub gruppe: Option<String>,
}

impl Target {
    pub fn new(role: Role, scope: Scope, gruppe: Option<String>) -> Option<Target> {
        Some(Target { who: Who::of(role)?, role, scope, gruppe })
    }

    /// A link that lets people lead is for one person: whoever finds it later does not get in.
    pub fn offer(&self, valid_days: u32) -> Offer {
        let max_uses = if self.who == Who::Leads { 1 } else { MANY };
        Offer { role: self.role, scope: self.scope.clone(), label: String::new(), valid_days, max_uses }
    }
}

/// The places for `who`: the whole Aktion, then the Gruppen by name.
pub fn places(targets: &[Target], who: Who) -> Vec<Target> {
    let mut out: Vec<Target> = targets.iter().filter(|t| t.who == who).cloned().collect();
    out.sort_by_key(|t| t.gruppe.as_ref().map(|g| g.to_lowercase()));
    out
}

/// Where the choice stands: at `tapped`, the place the person chose, if it is there for these people, else at the first Gruppe. (Only a tap
/// counts: people for whom there is only the whole Aktion must not leave it chosen for the next.)
pub fn start_at(places: &[Target], tapped: Option<&Scope>) -> usize {
    tapped.and_then(|b| places.iter().position(|t| t.scope == *b)).or_else(|| places.iter().position(|t| t.gruppe.is_some())).unwrap_or(0)
}

/// Which of `names` to show, and how many are left out: what fits the search, everything once `all` is asked for, else the first few and the
/// chosen one.
pub fn shown(names: &[String], chosen: usize, query: &str, all: bool) -> (Vec<usize>, usize) {
    if !query.trim().is_empty() {
        return ((0..names.len()).filter(|n| super::search::fits(&names[*n], query)).collect(), 0);
    }
    if all || names.len() <= FIRST + 1 {
        return ((0..names.len()).collect(), 0);
    }
    let first = if chosen < FIRST { FIRST } else { FIRST - 1 };
    let some: Vec<usize> = (0..names.len()).filter(|n| *n < first || *n == chosen).collect();
    let left = names.len() - some.len();
    (some, left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_rights::{AktionId, GruppeId, OrgId};

    fn target(role: Role, gruppe: Option<&str>) -> Target {
        let (org, aktion) = (OrgId::new("o"), AktionId::new("a"));
        let scope = match gruppe {
            Some(g) => Scope::Gruppe { org, aktion, gruppe: GruppeId::new(g) },
            None => Scope::Aktion { org, aktion },
        };
        Target::new(role, scope, gruppe.map(Into::into)).unwrap()
    }

    #[test]
    fn who_leads_leads_a_gruppe_or_the_aktion() {
        let all = [target(Role::Lead, Some("Süd")), target(Role::Admin, None), target(Role::Member, None), target(Role::Lead, Some("nord"))];
        let leads = places(&all, Who::Leads);
        assert_eq!(
            leads.iter().map(|t| (t.role, t.gruppe.as_deref())).collect::<Vec<_>>(),
            [(Role::Admin, None), (Role::Lead, Some("nord")), (Role::Lead, Some("Süd"))]
        );
        assert_eq!(start_at(&leads, None), 1, "a Gruppe first, not everything");
        assert_eq!(start_at(&leads, Some(&leads[2].scope)), 2, "the place stays when somebody else is chosen");
        assert_eq!(start_at(&places(&all, Who::Members), Some(&leads[2].scope)), 0, "if it is there");
    }

    #[test]
    fn only_one_person_leads_by_a_link() {
        assert_eq!(target(Role::Admin, None).offer(1).max_uses, 1);
        assert_eq!(target(Role::Lead, Some("n")).offer(1).max_uses, 1);
        assert_eq!(target(Role::Member, Some("n")).offer(28), Offer { max_uses: 100, valid_days: 28, ..target(Role::Member, Some("n")).offer(1) });
    }

    #[test]
    fn a_long_list_starts_short_and_keeps_the_chosen_one() {
        let names = |n: usize| (0..n).map(|i| format!("Gruppe {i}")).collect::<Vec<_>>();
        assert_eq!(shown(&names(6), 0, "", false), ((0..6).collect(), 0), "one more is no reason for a button");
        assert_eq!(shown(&names(40), 2, "", false), (vec![0, 1, 2, 3, 4], 35));
        assert_eq!(shown(&names(40), 33, "", false), (vec![0, 1, 2, 3, 33], 35));
        assert_eq!(shown(&names(40), 33, "", true).0.len(), 40);
        assert_eq!(shown(&names(40), 0, "gruppe 17", false), (vec![17], 0));
    }
}
