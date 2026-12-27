//! The tiles of the menu on a phone: which there are, for whom, what each says and where it leads. A new tile is one entry in [`KACHELN`],
//! nothing else; its words come from `i18n/`.
use super::{stand, uhr};
use crate::{
    app::{
        rights,
        state::{Place, StudioTab},
    },
    text::t,
    ui::IconName,
};
use fm_client::Device;

/// What a tile is worked out from.
pub struct Blick<'a> {
    pub device: &'a Device,
    /// How many people the directory names to this person.
    pub team: usize,
    /// Can something be reported here? Not in the try-out.
    pub melden: bool,
    /// The time of the device.
    pub now: u64,
}

/// Where a tile leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Ziel {
    Liste(StudioTab),
    Ort(Place),
    /// Writing down an idea.
    Idee,
}

struct Kachel {
    icon: IconName,
    name: fn() -> String,
    /// The one number or word worth knowing before it is opened.
    wert: fn(&Blick) -> Option<String>,
    ziel: fn(&Blick) -> Ziel,
    /// Who sees it: a hint from the rights, like every offer.
    wer: fn(&Blick) -> bool,
}

/// In the order they stand. The first one is the wide one.
const KACHELN: &[Kachel] = &[
    Kachel { icon: IconName::Flag, name: || t().navigation_laeufe(), wert: laeufe, ziel: |_| Ziel::Liste(StudioTab::Laeufe), wer: |_| true },
    Kachel {
        icon: IconName::MapPin,
        name: || t().navigation_gebiete(),
        wert: |b| stand::total(b.device, b.now).map(|p| t().gebiete_prozent(p)),
        ziel: |_| Ziel::Liste(StudioTab::Gebiete),
        wer: |_| true,
    },
    Kachel {
        icon: IconName::Users,
        name: || t().navigation_team(),
        wert: |b| (b.team > 0).then(|| b.team.to_string()),
        ziel: |_| Ziel::Liste(StudioTab::Personen),
        wer: |b| rights::in_a_team(b.device, b.now),
    },
    Kachel {
        icon: IconName::Chart,
        name: || t().bilanz_fortschritt(),
        wert: |_| None,
        ziel: |_| Ziel::Ort(Place::Fortschritt),
        wer: |b| rights::may_see_progress(b.device, b.now),
    },
    Kachel {
        icon: IconName::Link,
        name: || t().allgemein_einladen(),
        wert: |_| None,
        ziel: |_| Ziel::Ort(Place::Invite),
        wer: |b| rights::may_manage_people(b.device, b.now),
    },
    Kachel {
        icon: IconName::Shield,
        name: || t().navigation_aktion(),
        wert: |_| None,
        ziel: |_| Ziel::Ort(Place::Aktion),
        wer: |b| rights::may_run_aktion(b.device, b.now),
    },
    Kachel { icon: IconName::Warning, name: || t().meldung_titel(), wert: |_| None, ziel: |_| Ziel::Ort(Place::MeldenBereich), wer: |b| b.melden },
    Kachel { icon: IconName::Message, name: || t().meldung_idee(), wert: |_| None, ziel: |_| Ziel::Idee, wer: |b| b.melden },
    Kachel { icon: IconName::Help, name: || t().navigation_hilfe(), wert: |_| None, ziel: |_| Ziel::Ort(Place::Help), wer: |_| true },
    Kachel { icon: IconName::Settings, name: || t().navigation_einstellungen(), wert: |_| None, ziel: |_| Ziel::Ort(Place::Settings), wer: |_| true },
];

/// The clock of the own Lauf, else how many are under way.
fn laeufe(b: &Blick) -> Option<String> {
    if let Some(own) = uhr::own(b.device) {
        return Some(uhr::reading(b.device, own, b.now));
    }
    let n = super::overview::running(b.device.world()).len();
    (n > 0).then(|| t().laeufe_laufen(n as u32))
}

/// A tile as the menu shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Gezeigt {
    pub icon: IconName,
    pub name: String,
    pub wert: Option<String>,
    pub ziel: Ziel,
}

/// The tiles this person sees.
pub fn kacheln(blick: &Blick) -> Vec<Gezeigt> {
    let shown = KACHELN.iter().filter(|k| (k.wer)(blick));
    shown.map(|k| Gezeigt { icon: k.icon, name: (k.name)(), wert: (k.wert)(blick), ziel: (k.ziel)(blick) }).collect()
}

/// What is left of the time window of the Aktion, in days of the calendar (`heute`, `von`, `bis` are counted in days). `None` without an end
/// ahead, and once it is over.
pub fn restzeit(heute: i64, von: Option<i64>, bis: Option<i64>) -> Option<String> {
    let days = |n: i64| u32::try_from(n).unwrap_or(0);
    if let Some(von) = von.filter(|von| *von > heute) {
        return Some(t().navigation_beginnt(days(von - heute)));
    }
    match bis? - heute {
        0 => Some(t().navigation_letzter_tag()),
        n if n > 0 => Some(t().navigation_tage(days(n))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::probe::{device, guest, NOW};
    use fm_local::Persona;

    fn seen(persona: Persona) -> Vec<Gezeigt> {
        kacheln(&Blick { device: &device(persona), team: 8, melden: false, now: NOW })
    }

    fn names(persona: Persona) -> String {
        seen(persona).into_iter().map(|k| k.name).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn each_role_sees_what_it_can_use() {
        assert_eq!(names(Persona::Admin), "Läufe Gebiete Team Fortschritt Einladen Aktion Hilfe Einstellungen");
        assert_eq!(names(Persona::Lead), "Läufe Gebiete Team Fortschritt Einladen Hilfe Einstellungen");
        assert_eq!(names(Persona::Member), "Läufe Gebiete Team Fortschritt Hilfe Einstellungen", "a member invites nobody");
        assert_eq!(names(Persona::Helper), "Läufe Gebiete Fortschritt Hilfe Einstellungen", "a helper belongs to no Gruppe");
        assert_eq!(names(Persona::Viewer), "Läufe Gebiete Fortschritt Hilfe Einstellungen");
        let guest = kacheln(&Blick { device: &guest(), team: 0, melden: true, now: NOW });
        assert_eq!(
            guest.iter().map(|k| k.name.as_str()).collect::<Vec<_>>().join(" "),
            "Läufe Gebiete Melden Idee Hilfe Einstellungen",
            "a guest of one Lauf, on a server"
        );
    }

    #[test]
    fn a_tile_says_the_number_that_matters() {
        let of = |persona, name: &str| seen(persona).into_iter().find(|k| k.name == name).and_then(|k| k.wert);
        assert_eq!(of(Persona::Member, "Läufe").as_deref(), Some("1 läuft"));
        assert_eq!(of(Persona::Lead, "Läufe").as_deref(), Some("50:00"), "the own Lauf shows its clock");
        assert_eq!(of(Persona::Admin, "Team").as_deref(), Some("8"));
        assert_eq!(of(Persona::Admin, "Gebiete"), stand::total(&device(Persona::Admin), NOW).map(|p| format!("{p} %")));
        assert_eq!(of(Persona::Admin, "Hilfe"), None);
        let nobody = kacheln(&Blick { device: &device(Persona::Admin), team: 0, melden: false, now: NOW });
        assert!(nobody.iter().all(|k| k.name != "Team" || k.wert.is_none()), "not loaded yet: no number, not a zero");
    }

    #[test]
    fn what_is_left_is_counted_in_days_of_the_calendar() {
        assert_eq!(restzeit(100, Some(90), Some(105)).as_deref(), Some("Noch 5 Tage"));
        assert_eq!(restzeit(104, None, Some(105)).as_deref(), Some("Noch 1 Tag"));
        assert_eq!(restzeit(105, None, Some(105)).as_deref(), Some("Letzter Tag"));
        assert_eq!(restzeit(106, None, Some(105)), None, "over");
        assert_eq!(restzeit(88, Some(90), Some(105)).as_deref(), Some("Beginnt in 2 Tagen"));
        assert_eq!(restzeit(100, Some(90), None), None, "no end, nothing left to count");
        assert_eq!(restzeit(100, None, None), None);
    }
}
