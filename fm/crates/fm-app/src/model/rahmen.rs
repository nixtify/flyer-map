//! What a person changes on the page of the Aktion, until they save it. Only what they touched is held: the rest follows what others do
//! meanwhile. What is allowed is not decided here but by the core (`Core::check`). Pure, tested without a browser.
use super::overview;
use fm_domain::{Lauf, Rahmen, RahmenIn, Stand, World};
use fm_rights::Aufgabe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub name: Option<String>,
    /// The time window: touched, and then a moment or none.
    pub von: Option<Option<u64>>,
    pub bis: Option<Option<u64>>,
    pub verteilen: Option<Stand>,
    pub einsammeln: Option<Stand>,
}

impl Draft {
    /// The frame as it would be, over the one that is.
    pub fn rahmen(&self, now: &Rahmen) -> RahmenIn {
        let old = RahmenIn::of(now);
        RahmenIn {
            von: self.von.unwrap_or(old.von),
            bis: self.bis.unwrap_or(old.bis),
            verteilen: self.verteilen.unwrap_or(old.verteilen),
            einsammeln: self.einsammeln.unwrap_or(old.einsammeln),
            base_rev: old.base_rev,
        }
    }

    pub fn put(&mut self, aufgabe: Aufgabe, stand: Stand) {
        match aufgabe {
            Aufgabe::Verteilen => self.verteilen = Some(stand),
            Aufgabe::Einsammeln => self.einsammeln = Some(stand),
        }
    }

    /// Saved: what was sent leaves the draft. What was changed again while the answer was on its way stays.
    pub fn saved(&mut self, sent: &Draft) {
        fn keep<T: PartialEq>(now: &mut Option<T>, sent: &Option<T>) {
            if now == sent {
                *now = None;
            }
        }
        keep(&mut self.name, &sent.name);
        keep(&mut self.von, &sent.von);
        keep(&mut self.bis, &sent.bis);
        keep(&mut self.verteilen, &sent.verteilen);
        keep(&mut self.einsammeln, &sent.einsammeln);
    }

    /// The new name, if it is another than the one that is.
    pub fn new_name(&self, now: &str) -> Option<&str> {
        self.name.as_deref().map(str::trim).filter(|n| *n != now)
    }
}

pub fn stand(rahmen: &RahmenIn, aufgabe: Aufgabe) -> Stand {
    match aufgabe {
        Aufgabe::Verteilen => rahmen.verteilen,
        Aufgabe::Einsammeln => rahmen.einsammeln,
    }
}

/// How many Läufe would end with this frame in a task: those under way, if it runs now and then no longer does.
pub fn ending(world: &World, new: &RahmenIn, aufgabe: Aufgabe) -> usize {
    if !world.rahmen.runs(aufgabe) || stand(new, aufgabe) == Stand::Laeuft {
        return 0;
    }
    let of = |l: &&Lauf| world.gebiet(&l.blatt.gebiet).and_then(|g| g.aufgabe(&l.blatt)) == Some(aufgabe);
    overview::running(world).into_iter().filter(of).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::probe;
    use fm_domain::{Change, LaufStatus};
    use fm_local::Persona;

    #[test]
    fn saving_takes_only_what_was_sent() {
        let sent = Draft { name: Some("Winter".into()), von: Some(Some(5)), verteilen: Some(Stand::Abgeschlossen), ..Draft::default() };
        let mut draft = sent.clone();
        // while the answer was on its way
        draft.name = Some("Winter 2".into());
        draft.bis = Some(Some(9));
        draft.put(Aufgabe::Verteilen, Stand::Laeuft);
        draft.saved(&sent);
        assert_eq!(draft, Draft { name: Some("Winter 2".into()), bis: Some(Some(9)), verteilen: Some(Stand::Laeuft), ..Draft::default() });
        let mut untouched = sent.clone();
        untouched.saved(&sent);
        assert_eq!(untouched, Draft::default());
    }

    #[test]
    fn the_laeufe_that_end_are_those_under_way_in_the_task() {
        let mut world = probe::device(Persona::Admin).world().clone();
        world.rahmen.verteilen.stand = Stand::Laeuft;
        world.rahmen.einsammeln.stand = Stand::Laeuft;
        let closed = |a| {
            let mut draft = Draft::default();
            draft.put(a, Stand::Abgeschlossen);
            draft
        };
        let count = |world: &World, a| ending(world, &closed(a).rahmen(&world.rahmen), a);
        assert_eq!(count(&world, Aufgabe::Verteilen), 1, "the one of the try-out");
        assert_eq!(count(&world, Aufgabe::Einsammeln), 0, "none of the other task");
        assert_eq!(ending(&world, &RahmenIn::of(&world.rahmen), Aufgabe::Verteilen), 0, "it goes on running");

        let lauf = world.laeufe.values_mut().find(|l| l.status == LaufStatus::Active).expect("one is under way");
        lauf.uhr.push(Change { at: lauf.started_at + 1, persons: lauf.persons, paused: true });
        assert_eq!(count(&world, Aufgabe::Verteilen), 1, "a paused one is under way too");

        world.rahmen.verteilen.stand = Stand::Geplant;
        assert_eq!(count(&world, Aufgabe::Verteilen), 0, "what does not run ends nothing");
    }

    #[test]
    fn what_was_not_touched_follows_the_others() {
        let mut draft = Draft::default();
        let mut now = Rahmen { von: Some(5), rev: 3, ..Rahmen::default() };
        assert_eq!(draft.rahmen(&now), RahmenIn::of(&now), "nothing touched, nothing changed");
        draft.put(Aufgabe::Einsammeln, Stand::Geplant);
        now.bis = Some(9);
        now.rev = 4;
        let new = draft.rahmen(&now);
        assert_eq!((new.von, new.bis, new.base_rev), (Some(5), Some(9), 4));
        assert_eq!((new.verteilen, new.einsammeln), (Stand::Laeuft, Stand::Geplant));
        draft.von = Some(None);
        assert_eq!(draft.rahmen(&now).von, None, "a day can be taken out again");
    }

    #[test]
    fn a_name_is_new_only_when_it_differs() {
        let named = |n: &str| Draft { name: Some(n.into()), ..Draft::default() };
        assert_eq!(Draft::default().new_name("Herbst"), None);
        assert_eq!(named(" Herbst ").new_name("Herbst"), None);
        assert_eq!(named("Winter").new_name("Herbst"), Some("Winter"));
        assert_eq!(named("  ").new_name("Herbst"), Some(""), "an empty one is a change, and none that can be saved");
    }
}
