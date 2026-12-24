use crate::{AktionId, GebietId, GruppeId, LaufId, OrgId};
use serde::{Deserialize, Serialize};

/// Where a grant applies. Wider scopes cover narrower ones: Organisation ⊃ Aktion ⊃ Gruppe ⊃ Gebiet.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Scope {
    Organisation {
        org: OrgId,
    },
    Aktion {
        org: OrgId,
        aktion: AktionId,
    },
    Gruppe {
        org: OrgId,
        aktion: AktionId,
        gruppe: GruppeId,
    },
    Gebiet {
        org: OrgId,
        aktion: AktionId,
        gebiet: GebietId,
    },
    /// One Lauf: the sheet it is in, as long as it is under way.
    Lauf {
        org: OrgId,
        aktion: AktionId,
        lauf: LaufId,
    },
}

impl Scope {
    pub fn org(&self) -> &OrgId {
        match self {
            Scope::Organisation { org } | Scope::Aktion { org, .. } | Scope::Gruppe { org, .. } | Scope::Gebiet { org, .. } | Scope::Lauf { org, .. } => org,
        }
    }

    pub fn aktion(&self) -> Option<&AktionId> {
        match self {
            Scope::Organisation { .. } => None,
            Scope::Aktion { aktion, .. } | Scope::Gruppe { aktion, .. } | Scope::Gebiet { aktion, .. } | Scope::Lauf { aktion, .. } => Some(aktion),
        }
    }

    /// 0 = Organisation, 1 = Aktion, 2 = Gruppe, Gebiet or Lauf.
    pub fn depth(&self) -> u8 {
        match self {
            Scope::Organisation { .. } => 0,
            Scope::Aktion { .. } => 1,
            Scope::Gruppe { .. } | Scope::Gebiet { .. } | Scope::Lauf { .. } => 2,
        }
    }
}

/// The columns a scope is stored in (the directory keeps one row shape for grants and invitations). A Lauf is stored as a place of the kind `aktion`
/// that names a Lauf: the table allows no further kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeColumns {
    pub kind: &'static str,
    pub org: String,
    pub aktion: Option<String>,
    pub gruppe: Option<String>,
    pub gebiet: Option<String>,
    pub lauf: Option<String>,
}

impl Scope {
    pub fn columns(&self) -> ScopeColumns {
        let empty = ScopeColumns {
            kind: "organisation",
            org: self.org().0.clone(),
            aktion: self.aktion().map(|a| a.0.clone()),
            gruppe: None,
            gebiet: None,
            lauf: None,
        };
        match self {
            Scope::Organisation { .. } => empty,
            Scope::Aktion { .. } => ScopeColumns { kind: "aktion", ..empty },
            Scope::Gruppe { gruppe, .. } => ScopeColumns { kind: "gruppe", gruppe: Some(gruppe.0.clone()), ..empty },
            Scope::Gebiet { gebiet, .. } => ScopeColumns { kind: "gebiet", gebiet: Some(gebiet.0.clone()), ..empty },
            Scope::Lauf { lauf, .. } => ScopeColumns { kind: "aktion", lauf: Some(lauf.0.clone()), ..empty },
        }
    }

    /// `None` when the columns do not make a scope (a row that was edited by hand).
    pub fn from_columns(kind: &str, org: &str, aktion: Option<&str>, gruppe: Option<&str>, gebiet: Option<&str>, lauf: Option<&str>) -> Option<Scope> {
        let (org, aktion) = (OrgId::new(org), aktion.map(AktionId::new));
        if let Some(lauf) = lauf {
            return (kind == "aktion").then_some(Scope::Lauf { org, aktion: aktion?, lauf: LaufId::new(lauf) });
        }
        match kind {
            "organisation" => Some(Scope::Organisation { org }),
            "aktion" => Some(Scope::Aktion { org, aktion: aktion? }),
            "gruppe" => Some(Scope::Gruppe { org, aktion: aktion?, gruppe: GruppeId::new(gruppe?) }),
            "gebiet" => Some(Scope::Gebiet { org, aktion: aktion?, gebiet: GebietId::new(gebiet?) }),
            _ => None,
        }
    }
}
