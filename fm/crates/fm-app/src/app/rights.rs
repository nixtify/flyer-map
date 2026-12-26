//! What to offer: hints from the person's rights, for showing or hiding a control. The server decides; these only keep the screen honest.
use fm_client::Device;
use fm_domain::Action;
use fm_rights::{decide, Capability, Resource, Role};

/// Does the person hold this somewhere in the Aktion?
pub fn holds(device: &Device, capability: Capability, now: u64) -> bool {
    device.holds(capability, now)
}

/// May the person draw a Gebiet somewhere (anywhere, or in the own Gruppe)?
pub fn may_draw(device: &Device, now: u64) -> bool {
    holds(device, Capability::DrawArea, now)
}

/// May the person run the Aktion (Gruppen, everyone's rights)?
pub fn may_run_aktion(device: &Device, now: u64) -> bool {
    let me = device.me();
    let frame = device.aktion();
    decide(&me.access, now, Action::ManageAktion, &Resource::aktion(&frame.org, &frame.aktion)).is_allowed()
}

/// May the person hand out rights (invite, take away)?
pub fn may_manage_people(device: &Device, now: u64) -> bool {
    device.me().access.active(now).any(|g| g.has(Capability::ManagePeople) && !g.role.may_hand_out().is_empty())
}

/// Does the person run the Aktion or belong to a Gruppe? (A Helper, a Viewer and a guest work or look on their own.)
pub fn in_a_team(device: &Device, now: u64) -> bool {
    device.me().access.active(now).any(|g| matches!(g.role, Role::Owner | Role::Admin | Role::Lead | Role::Member))
}

/// May the person see how far everybody is? A guest of a Lauf knows only that Lauf.
pub fn may_see_progress(device: &Device, now: u64) -> bool {
    let frame = device.aktion();
    decide(&device.me().access, now, Action::Overview, &Resource::aktion(&frame.org, &frame.aktion)).is_allowed()
}

/// May the person compare the Gruppen (Auswertung)? Whoever plans with it: who leads a Gruppe or runs the Aktion.
pub fn may_compare(device: &Device, now: u64) -> bool {
    device.me().access.active(now).any(|g| g.has(Capability::ManageGroup))
}
