//! Making the map of a Gebiet, step by step, as the person sees it (as v5: "Kartendaten werden geladen · 2/5"): which part of map, which
//! step, which server is asked; and when it failed, why. Pure, tested without a browser.
use crate::text::t;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The part is looked for among the prepared ones.
    Loading,
    /// The raw data of the part is asked of this server.
    Asking(String),
    /// The street engine works on it (on the background thread).
    Deriving,
    /// The finished part goes up.
    Uploading,
    /// The part is up. Once all are, they are put together and the houses counted.
    Pinning,
    /// It did not work; the words say why.
    Failed(String),
}

impl Step {
    /// How many of the three steps of a part lie behind it.
    fn behind(&self) -> u32 {
        match self {
            Step::Loading | Step::Asking(_) | Step::Failed(_) => 0,
            Step::Deriving => 1,
            Step::Uploading => 2,
            Step::Pinning => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Making {
    /// Which run it is: the same Gebiet can be begun anew while the one before is still under way.
    pub run: u32,
    /// The name of the Gebiet.
    pub name: String,
    /// Where each part is: several are under way at a time.
    pub parts: Vec<Step>,
}

impl Making {
    pub fn new(name: String, parts: u32) -> Making {
        static RUNS: AtomicU32 = AtomicU32::new(0);
        Making { run: RUNS.fetch_add(1, Ordering::Relaxed), name, parts: vec![Step::Loading; parts.max(1) as usize] }
    }

    /// The part (from 1) has come to this step.
    pub fn at(&mut self, part: u32, step: Step) {
        if let Some(at) = self.parts.get_mut(part.saturating_sub(1) as usize) {
            *at = step;
        }
    }

    fn failure(&self) -> Option<&String> {
        self.parts.iter().find_map(|s| if let Step::Failed(why) = s { Some(why) } else { None })
    }

    pub fn failed(&self) -> bool {
        self.failure().is_some()
    }

    /// "Kartendaten laden · Teil 2 von 4 · overpass-api.de": the part that is furthest behind is what is waited for.
    pub fn words(&self) -> String {
        if let Some(why) = self.failure() {
            return why.clone();
        }
        let Some((n, step)) = self.parts.iter().enumerate().min_by_key(|(_, s)| s.behind()) else { return String::new() };
        let part = if self.parts.len() > 1 { format!(" · {}", t().karte_daten_teil(n as u32 + 1, self.parts.len() as u32)) } else { String::new() };
        match step {
            Step::Loading => format!("{}{part}", t().karte_daten_laden()),
            Step::Asking(host) => format!("{}{part} · {host}", t().karte_daten_laden()),
            Step::Deriving => format!("{}{part}", t().karte_daten_rechnen()),
            Step::Uploading => format!("{}{part}", t().karte_daten_hochladen()),
            Step::Pinning => t().karte_daten_zaehlen(),
            Step::Failed(why) => why.clone(),
        }
    }

    /// How far, in percent: three steps for each part, one at the end.
    pub fn percent(&self) -> u32 {
        if self.failed() {
            return 0;
        }
        self.parts.iter().map(Step::behind).sum::<u32>() * 100 / (self.parts.len() as u32 * 3 + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(steps: &[Step]) -> Making {
        Making { parts: steps.to_vec(), ..Making::new("Nord".into(), 1) }
    }

    #[test]
    fn it_names_the_part_that_is_waited_for() {
        use Step::*;
        let asking = || Asking("overpass-api.de".into());
        assert_eq!(at(&[Pinning, asking(), Loading, Uploading]).words(), "Kartendaten laden · Teil 2 von 4 · overpass-api.de");
        assert_eq!(at(&[Loading, Uploading]).words(), "Kartendaten laden · Teil 1 von 2", "our own server needs no name");
        assert_eq!(at(&[Deriving]).words(), "Straßen berechnen", "one part needs no count");
        assert_eq!(at(&[Pinning, Pinning, Uploading, Pinning]).words(), "Hochladen · Teil 3 von 4");
        assert_eq!(at(&[Pinning, Pinning]).words(), "Häuser zählen");
    }

    #[test]
    fn it_only_goes_forward_in_whatever_order_the_parts_come() {
        let mut making = Making::new("Nord".into(), 2);
        let mut seen = vec![making.percent()];
        for (part, step) in
            [(2, Step::Uploading), (1, Step::Asking("a".into())), (2, Step::Pinning), (1, Step::Deriving), (1, Step::Uploading), (1, Step::Pinning)]
        {
            making.at(part, step);
            seen.push(making.percent());
        }
        assert_eq!(seen, [0, 28, 28, 42, 57, 71, 85]);
        making.at(3, Step::Loading);
        assert_eq!(making.percent(), 85, "there is no third part");
    }

    #[test]
    fn one_part_that_failed_is_the_whole_that_failed() {
        let failed = at(&[Step::Uploading, Step::Failed("Die Kartendatenquelle …".into()), Step::Loading]);
        assert!(failed.failed() && failed.words().starts_with("Die Kartendatenquelle") && failed.percent() == 0);
    }
}
