//! The app's words for the codes of the server and the names of things. German, in one place.
use crate::text::t;
use fm_domain::{note::Flag, Reason, RingFault, Status};
use fm_rights::Role;

pub const LAUF_WHAT: &str = "Ein Lauf ist ein gemeinsamer Einsatz. Gezählt wird, was du und alle, die mitmachen, ab jetzt markieren.";
pub const LAUF_NOTHING_YET: &str = "In diesem Lauf ist noch nichts markiert.";
pub const LAUF_NOBODY_KNOWN: &str = "Wer in diesem Lauf markiert hat, wurde nicht festgehalten.";
pub const UPDATE_THERE: &str = "Neue Version ist da.";
pub const UPDATE_ENDS_TRYOUT: &str = "Neue Version da. Die Probe beginnt neu.";
pub const UPDATE_NOW: &str = "Jetzt aktualisieren";
/// The server speaks a newer version already.
pub const UPDATE_NEEDED: &str = "Diese Version der App ist zu alt. Die neue wird geladen, deine Änderungen bleiben auf dem Gerät.";

/// The day's share of maps is used up (fm-directory, `pieces.rs`).
pub const MAPS_ENOUGH_TODAY: &str = "Für heute sind genug Karten hochgeladen. Ab morgen früh geht es weiter.";

pub fn reason(reason: &Reason) -> &'static str {
    match reason {
        Reason::Forbidden { .. } => "dafür fehlt dir das Recht",
        Reason::NotFound => "das gibt es nicht (mehr)",
        Reason::BadId | Reason::BadKey | Reason::BadValue | Reason::BadClock => "die Angabe ist ungültig",
        Reason::BadName => "der Name passt nicht (1 bis 80 Zeichen)",
        Reason::BadText => "der Text ist leer oder zu lang",
        Reason::ClockSkew => "die Uhr des Geräts geht falsch",
        Reason::BadRing { fault: RingFault::TooFewPoints } => "ein Gebiet braucht mindestens drei Punkte",
        Reason::BadRing { fault: RingFault::SelfCrossing } => "der Umriss kreuzt sich selbst",
        Reason::BadRing { fault: RingFault::TooSmall } => "das Gebiet ist zu klein",
        Reason::BadRing { .. } => "der Umriss ist ungültig",
        Reason::TooLarge { .. } => "das ist zu viel auf einmal",
        Reason::LimitReached { .. } => "die Aktion hat davon schon so viele, wie sie darf",
        Reason::Exists => "das gibt es schon",
        Reason::Deleted => "das wurde gelöscht",
        Reason::NotDeleted => "das ist nicht gelöscht",
        Reason::RevMismatch { .. } => "jemand anderes hat es inzwischen geändert",
        Reason::WrongArt => "das passt nicht zur Art des Gebiets",
        Reason::BadParent => "die Gruppe oder das Hauptgebiet passt nicht",
        Reason::OutsideParent => "das Teilgebiet muss im Hauptgebiet liegen",
        Reason::Overlaps { .. } => "es überdeckt ein anderes Gebiet",
        Reason::HasChildren => "es hängt noch etwas daran",
        Reason::InUse => "das Gebiet ist gerade in Arbeit",
        Reason::NotFree => "hier sammelt eine Gruppe",
        Reason::NotCollected => "du sammelst hier gerade nicht",
        Reason::Elsewhere => "du sammelst schon in einem anderen Gebiet",
        Reason::GebietFertig => "das Gebiet ist schon fertig gemeldet",
        Reason::NotLeaf => "nur ein Gebiet ohne Teilgebiete kann übernommen werden",
        Reason::RunActive => "dort läuft schon ein Lauf",
        Reason::AufgabeRuht => "diese Aufgabe läuft gerade nicht",
        Reason::RunEnded => "der Lauf ist schon zu Ende",
        Reason::ConfirmMismatch { .. } => "inzwischen hat sich etwas geändert, bitte noch einmal prüfen",
        Reason::CidReused => "doppelt gesendet",
        Reason::Storage => "der Server konnte es gerade nicht speichern",
        Reason::Quota => "der Server ist für heute voll",
    }
}

pub fn status(status: Status) -> &'static str {
    match status {
        Status::Open => "Offen",
        Status::Completed => "Erledigt",
        Status::Later => "Später",
        Status::NotDeliverable => "Geht nicht",
    }
}

pub fn role(role: Role) -> &'static str {
    match role {
        Role::Owner => "Inhaber",
        Role::Admin => "Leitung der Aktion",
        Role::Lead => "Gruppenleitung",
        Role::Member => "Mitglied",
        Role::Helper => "Helfer",
        Role::Viewer => "Zuschauen",
        Role::Guest => "Gast im Lauf",
    }
}

/// What a role may do, in a few words (from `fm_rights::Role::capabilities` and `works_in`).
pub fn role_does(role: Role) -> &'static str {
    match role {
        Role::Owner => "Alles, auch die Sicherheit der Organisation",
        Role::Admin => "Alles in der Aktion",
        Role::Lead => "Führt eine Gruppe, lädt Mitglieder ein",
        Role::Member => "Verteilt und startet Läufe",
        Role::Helper => "Übernimmt Abholgebiete",
        Role::Viewer => "Sieht nur, wie weit es ist",
        Role::Guest => "Macht mit, solange der Lauf läuft",
    }
}

pub fn flag(flag: Flag) -> &'static str {
    flag.label()
}

/// "vor 5 Min.", "vor 2 Std.", "gerade eben": how long ago, from milliseconds.
pub fn ago(ms: u64) -> String {
    let min = ms / 60_000;
    match min {
        0 => "gerade eben".into(),
        1..=59 => format!("vor {min} Min."),
        _ if min < 48 * 60 => format!("vor {} Std.", min / 60),
        _ => format!("vor {} Tagen", min / (24 * 60)),
    }
}

/// "1 Haus", "12 Häuser".
pub fn houses(n: u32) -> String {
    if n == 1 {
        "1 Haus".into()
    } else {
        format!("{n} Häuser")
    }
}

/// How long a way is: "840 m", "12,4 km".
pub fn metres(m: f64) -> String {
    if m >= 1000.0 {
        format!("{:.1} km", m / 1000.0).replace('.', &t().allgemein_komma())
    } else {
        format!("{} m", (m / 10.0).round() as u32 * 10)
    }
}

/// How much ground that is: "3,4 ha", "1,82 km²" (as v5 said it).
pub fn ground(m2: f64) -> String {
    let (n, unit) = if m2 >= 1_000_000.0 { (format!("{:.2}", m2 / 1_000_000.0), "km²") } else { (format!("{:.1}", m2 / 10_000.0), "ha") };
    format!("{} {unit}", n.replace('.', &t().allgemein_komma()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_and_numbers_read_as_people_say_them() {
        assert_eq!(ago(0), "gerade eben");
        assert_eq!(ago(59_999), "gerade eben");
        assert_eq!(ago(5 * 60_000), "vor 5 Min.");
        assert_eq!(ago(125 * 60_000), "vor 2 Std.");
        assert_eq!(ago(3 * 24 * 60 * 60_000), "vor 3 Tagen");
        assert_eq!(houses(1), "1 Haus");
        assert_eq!(houses(0), "0 Häuser");
    }

    #[test]
    fn every_reason_has_words() {
        for r in [Reason::NotFound, Reason::Quota, Reason::Overlaps { with: None }, Reason::RevMismatch { current: 2 }] {
            assert!(!reason(&r).is_empty());
        }
    }
}
