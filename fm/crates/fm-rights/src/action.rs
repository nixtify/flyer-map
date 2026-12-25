use crate::Capability;

/// What someone wants to do. Every action needs one capability; the resource decides where it must hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// See the Aktion exists and its name, plus the outlines of the Gebiete in the tasks one works in.
    Enter,
    /// See the Aktion as a whole: its Gruppen, and who is there. Guests of a Lauf know only their Lauf.
    Overview,
    /// See the outline of a Gebiet (not its marks).
    Outline,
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
    CountPersons,
    LetIn,
    EditEnded,
    Sonderaenderung,
}

impl Action {
    /// What the switches of a Gruppe are about, in the order of [`Capability::OF_A_TEAM`].
    pub const OF_A_TEAM: [Action; 7] =
        [Action::Mark, Action::Annotate, Action::StartRun, Action::CountPersons, Action::LetIn, Action::EditEnded, Action::Sonderaenderung];

    /// The capability that must be held at the resource. `Enter`, `Overview` and `Outline` are answered from any grant in the Aktion.
    pub fn capability(self) -> Option<Capability> {
        Some(match self {
            Action::Enter | Action::Overview | Action::Outline => return None,
            Action::Read => Capability::Read,
            Action::ReadNotes => Capability::ReadNotes,
            Action::Mark => Capability::Mark,
            Action::Annotate => Capability::Annotate,
            Action::DrawArea => Capability::DrawArea,
            Action::ManageGroup => Capability::ManageGroup,
            Action::StartRun => Capability::StartRun,
            Action::Collect => Capability::Collect,
            Action::ManageAktion => Capability::ManageAktion,
            Action::ManagePeople => Capability::ManagePeople,
            Action::ManageSecurity => Capability::ManageSecurity,
            Action::WriteMessages => Capability::WriteMessages,
            Action::SetMarkers => Capability::SetMarkers,
            Action::SeeLocations => Capability::SeeLocations,
            Action::CountPersons => Capability::CountPersons,
            Action::LetIn => Capability::LetIn,
            Action::EditEnded => Capability::EditEnded,
            Action::Sonderaenderung => Capability::Sonderaenderung,
        })
    }
}
