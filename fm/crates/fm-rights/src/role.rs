//! Roles are named sets of capabilities, templates for a [`crate::Grant`]; the rules ask for capabilities, never for roles.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    /// Look at the map and the progress.
    Read,
    /// Read what others wrote on houses, points and Gebiete: for those who work there, not for everybody who looks.
    ReadNotes,
    /// Set the status of houses and streets.
    Mark,
    /// Write notes on houses, streets and Gebiete.
    Annotate,
    /// Draw, change and delete Gebiete.
    DrawArea,
    /// Change a Gruppe: name, colour, members.
    ManageGroup,
    /// Open, change and finish Läufe.
    StartRun,
    /// Take over a Gebiet to collect in, together with others: also one that is not one's Gruppe's, as long as it is given to none.
    Collect,
    /// Rename, archive or delete the Aktion; map data.
    ManageAktion,
    /// Invite, change and remove people; manage their devices.
    ManagePeople,
    /// Security settings of the Organisation; audit log.
    ManageSecurity,
    /// Write messages in a Lauf.
    WriteMessages,
    /// Set markers for the others of a Lauf.
    SetMarkers,
    /// See where the others are who share it.
    SeeLocations,
}

use Capability::*;

impl Capability {
    pub const ALL: [Capability; 14] = [
        Read,
        ReadNotes,
        Mark,
        Annotate,
        DrawArea,
        ManageGroup,
        StartRun,
        Collect,
        ManageAktion,
        ManagePeople,
        ManageSecurity,
        WriteMessages,
        SetMarkers,
        SeeLocations,
    ];

    /// The name it is stored and sent under.
    pub fn as_str(self) -> &'static str {
        match self {
            Read => "read",
            ReadNotes => "read-notes",
            Mark => "mark",
            Annotate => "annotate",
            DrawArea => "draw-area",
            ManageGroup => "manage-group",
            StartRun => "start-run",
            Collect => "collect",
            ManageAktion => "manage-aktion",
            ManagePeople => "manage-people",
            ManageSecurity => "manage-security",
            WriteMessages => "write-messages",
            SetMarkers => "set-markers",
            SeeLocations => "see-locations",
        }
    }

    pub fn parse(text: &str) -> Option<Capability> {
        Capability::ALL.into_iter().find(|c| c.as_str() == text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    /// Runs the Organisation.
    Owner,
    /// Runs one Aktion.
    Admin,
    /// Leads a Gruppe.
    Lead,
    /// Works in the Gebiete of a Gruppe.
    Member,
    /// Collects (Einsammeln) in a Gebiet taken over.
    Helper,
    /// Looks only.
    Viewer,
    /// Joined a Lauf by its link: works along where it is, while it is under way.
    Guest,
}

impl Role {
    pub const ALL: [Role; 7] = [Role::Owner, Role::Admin, Role::Lead, Role::Member, Role::Helper, Role::Viewer, Role::Guest];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Owner => "owner",
            Role::Admin => "admin",
            Role::Lead => "lead",
            Role::Member => "member",
            Role::Helper => "helper",
            Role::Viewer => "viewer",
            Role::Guest => "guest",
        }
    }

    pub fn parse(text: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.as_str() == text)
    }

    pub fn capabilities(self) -> &'static [Capability] {
        match self {
            Role::Owner => &Capability::ALL,
            Role::Admin => &[
                Read,
                ReadNotes,
                Mark,
                Annotate,
                DrawArea,
                ManageGroup,
                StartRun,
                Collect,
                ManageAktion,
                ManagePeople,
                WriteMessages,
                SetMarkers,
                SeeLocations,
            ],
            Role::Lead => &[Read, ReadNotes, Mark, Annotate, DrawArea, ManageGroup, StartRun, Collect, ManagePeople, WriteMessages, SetMarkers, SeeLocations],
            // members start their own Läufe (owner, 2026-11-29): a Lauf is the work of the group, not of its lead
            Role::Member => &[Read, ReadNotes, Mark, Annotate, StartRun, Collect, WriteMessages, SetMarkers, SeeLocations],
            Role::Helper => &[Read, ReadNotes, Mark, Annotate, Collect, WriteMessages, SetMarkers, SeeLocations],
            Role::Viewer => &[Read],
            Role::Guest => &[Read, ReadNotes, Mark, Annotate, WriteMessages, SetMarkers, SeeLocations],
        }
    }

    /// The capabilities at a scope of the given depth (0 Organisation, 1 Aktion, 2 Gruppe or Gebiet). Only the Helper differs by depth: invited
    /// into an Aktion a Helper may look and take a Gebiet over; the grant made by taking it over (at the Gebiet) is what allows marking there.
    pub fn capabilities_at(self, depth: u8) -> &'static [Capability] {
        match (self, depth) {
            (Role::Helper, 0 | 1) => &[Read, Collect],
            _ => self.capabilities(),
        }
    }

    /// Which tasks the role works in at a scope. A Helper only collects. A Member invited into a single Gebiet (by the link of a Lauf) only
    /// distributes: the grant does not name a task, and collecting there is somebody else's. Everybody else does what their Gruppe or the Aktion
    /// is given.
    pub fn works_in(self, aufgabe: crate::Aufgabe, scope: &crate::Scope) -> bool {
        match (self, scope) {
            (Role::Helper, _) => aufgabe == crate::Aufgabe::Einsammeln,
            (Role::Member, crate::Scope::Gebiet { .. }) => aufgabe == crate::Aufgabe::Verteilen,
            _ => true,
        }
    }

    /// Whose outlines the role sees all over the Aktion, not only where it works. What no Gruppe collects in is left to the Helpers: it does not
    /// concern the Gruppen.
    pub fn sees_outlines(self, aufgabe: crate::Aufgabe, scope: &crate::Scope, given: bool) -> bool {
        let left_to_helpers = aufgabe == crate::Aufgabe::Einsammeln && !given;
        self.works_in(aufgabe, scope) && !(left_to_helpers && matches!(self, Role::Lead | Role::Member))
    }

    /// Does the role make sense at this scope? (An Owner is for the Organisation, a Lead for a Gruppe, and so on.)
    pub fn fits(self, scope: &crate::Scope) -> bool {
        use crate::Scope::*;
        matches!(
            (self, scope),
            (Role::Owner, Organisation { .. })
                | (Role::Admin, Organisation { .. } | Aktion { .. })
                | (Role::Lead, Gruppe { .. })
                | (Role::Member, Gruppe { .. } | Gebiet { .. })
                | (Role::Helper, Aktion { .. } | Gebiet { .. })
                | (Role::Viewer, Organisation { .. } | Aktion { .. } | Gruppe { .. } | Gebiet { .. })
                | (Role::Guest, Lauf { .. })
        )
    }

    /// The roles this role may hand out, with the right to manage people at a scope that covers it (see [`crate::hand_out`]). A Member manages nobody
    /// unless that was added for this one person.
    pub fn may_hand_out(self) -> &'static [Role] {
        match self {
            Role::Owner => &Role::ALL,
            Role::Admin => &[Role::Admin, Role::Lead, Role::Member, Role::Helper, Role::Viewer, Role::Guest],
            Role::Lead => &[Role::Member, Role::Viewer],
            Role::Member => &[Role::Member, Role::Viewer],
            Role::Helper | Role::Viewer | Role::Guest => &[],
        }
    }
}
