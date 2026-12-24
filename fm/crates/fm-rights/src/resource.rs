use crate::{AktionId, GebietId, GruppeId, LaufId, OrgId, Scope};
use serde::{Deserialize, Serialize};

/// The two tasks of an Aktion. Each has its own marks, its own Läufe and its own Zuteilung: the same Gebiet can be distributed by one Gruppe and
/// collected by another, and neither sees or changes what the other did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Aufgabe {
    Verteilen,
    Einsammeln,
}

impl Aufgabe {
    pub const ALL: [Aufgabe; 2] = [Aufgabe::Verteilen, Aufgabe::Einsammeln];
}

/// What a right is asked about: where in the tree the thing lives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub org: OrgId,
    pub aktion: Option<AktionId>,
    /// The Gruppe it belongs to (the one a Gebiet is given to for the task, or the Gruppe itself).
    pub gruppe: Option<GruppeId>,
    pub gebiet: Option<GebietId>,
    /// For Gebiete and what hangs on them (marks, notes, Läufe): in which task.
    pub aufgabe: Option<Aufgabe>,
    /// The Läufe that let their guests in there now.
    pub laeufe: Vec<LaufId>,
}

impl Resource {
    /// The place a scope stands for (what managing people at that scope is asked about).
    pub fn of_scope(scope: &Scope) -> Resource {
        match scope {
            Scope::Organisation { org } => Resource::organisation(org),
            Scope::Aktion { org, aktion } => Resource::aktion(org, aktion),
            Scope::Gruppe { org, aktion, gruppe } => Resource::gruppe(org, aktion, gruppe),
            Scope::Gebiet { org, aktion, gebiet } => Resource { gebiet: Some(gebiet.clone()), ..Resource::aktion(org, aktion) },
            Scope::Lauf { org, aktion, lauf } => Resource { laeufe: vec![lauf.clone()], ..Resource::aktion(org, aktion) },
        }
    }

    pub fn organisation(org: &OrgId) -> Resource {
        Resource { org: org.clone(), aktion: None, gruppe: None, gebiet: None, aufgabe: None, laeufe: Vec::new() }
    }

    pub fn aktion(org: &OrgId, aktion: &AktionId) -> Resource {
        Resource { aktion: Some(aktion.clone()), ..Resource::organisation(org) }
    }

    pub fn gruppe(org: &OrgId, aktion: &AktionId, gruppe: &GruppeId) -> Resource {
        Resource { gruppe: Some(gruppe.clone()), ..Resource::aktion(org, aktion) }
    }

    /// A Gebiet in one task; `gruppe` is the Gruppe it is given to for that task.
    pub fn gebiet(org: &OrgId, aktion: &AktionId, gebiet: &GebietId, aufgabe: Aufgabe, gruppe: Option<&GruppeId>) -> Resource {
        Resource { gebiet: Some(gebiet.clone()), aufgabe: Some(aufgabe), gruppe: gruppe.cloned(), ..Resource::aktion(org, aktion) }
    }
}
