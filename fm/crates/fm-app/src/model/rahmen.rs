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
