//! A Meldung while it is being written: what an error message begins, what the person adds, and what comes back unsent.
use crate::{
    core::meldung::{Art, Bereich, Meldung},
    diag,
    model::meldung::{geraet, read, serious},
};
use fm_protocol::meldung::MAX_TEXT;

/// What is being written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub idee: bool,
    /// Where it hurts, if they said so; then the text may stay empty.
    pub bereich: Option<Bereich>,
    pub text: String,
    /// Whether the log goes along, once the person has said so.
    pub log: Option<bool>,
    /// The picture that goes along: a JPEG in base64.
    pub bild: Option<String>,
    /// One was picked and is being made small. It arrives here, whichever page is open by then.
    pub picking: bool,
    /// The log as it was read here: what was read is what is sent. Not read, it is gathered when it is sent.
    pub read: Option<String>,
    /// It was sent before and came back: under the same id the server takes it only once, should it have it after all.
    pub id: Option<String>,
    /// The error message it was begun from, as it was put into the text.
    pub quoted: String,
}

impl Draft {
    /// Begun from an error message: its words come first, the person adds theirs. What they have written already stays as it is.
    pub fn quote(&mut self, said: &str) {
        self.unquote();
        if self.text.trim().is_empty() && self.id.is_none() {
            if !self.is_worth_keeping() {
                *self = Draft::default();
            }
            // (what stands there with a picture stays, above all a log that was left out)
            self.idee = false;
            self.quoted = format!("{said}\n");
            self.text.clone_from(&self.quoted);
        }
    }

    /// Nothing was begun, and nothing came back.
    pub fn is_blank(&self) -> bool {
        self.where_it_hurts().is_none() && !self.is_worth_keeping()
    }

    /// Does it stay when the page is left? Where it hurts is one tap, and alone it would only surprise the next time.
    pub fn is_worth_keeping(&self) -> bool {
        !self.text.trim().is_empty() || self.bild.is_some() || self.picking || self.id.is_some()
    }

    /// Nothing was added to the message: it is not something the person wrote.
    pub fn unquote(&mut self) {
        if !self.quoted.is_empty() && self.text == self.quoted {
            self.text.clear();
        }
        self.quoted.clear();
    }

    /// The person changes it: from now on it is another Meldung than the one that came back.
    pub fn change(&mut self, f: impl FnOnce(&mut Draft)) {
        f(self);
        self.id = None;
    }

    /// `back` could not be sent. What was begun meanwhile stays, below it.
    pub fn take_back(&mut self, back: Draft) {
        if self.is_blank() {
            *self = back;
        } else {
            self.change(|d| {
                d.text = [back.text, std::mem::take(&mut d.text)].into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join("\n\n");
                d.bereich = d.bereich.or(back.bereich);
                d.bild = d.bild.take().or(back.bild);
                // whoever left the log out of one of them has left it out of both
                d.log = if [d.log, back.log].contains(&Some(false)) { Some(false) } else { d.log.or(back.log) };
            });
        }
    }

    pub fn art(&self) -> Art {
        if self.idee {
            Art::Idee
        } else {
            Art::Fehler
        }
    }

    /// Only a fault hurts somewhere.
    pub fn where_it_hurts(&self) -> Option<Bereich> {
        self.bereich.filter(|_| !self.idee)
    }

    /// Is there something to send?
    pub fn ready(&self) -> bool {
        let length = self.length();
        !self.picking && length <= MAX_TEXT && (length > 0 || self.where_it_hurts().is_some() || (self.bild.is_some() && !self.idee))
    }

    /// Does the log go along? Only if the person chose it; for the `leitung`, who gets the reports, it is chosen from the start.
    pub fn with_log(&self, leitung: bool) -> bool {
        !self.idee && self.log.unwrap_or(leitung)
    }

    /// All that is sent of it. The page that shows it before and the sending take it from here; the page leaves out the id and the Aktion.
    pub fn meldung(&self, id: String, aktion_id: String, written_at: u64, log: Option<String>) -> Meldung {
        let bereich = self.where_it_hurts();
        let noticed = read(log.as_deref()).map(|l| l.report.findings).unwrap_or_default();
        Meldung {
            id,
            aktion_id,
            art: self.art(),
            text: self.text.trim().to_string(),
            version: diag::version(),
            geraet: geraet(&diag::device()),
            written_at,
            log,
            bereich,
            bild: self.bild.clone(),
            schwer: !self.idee && serious(bereich, &noticed),
        }
    }

    /// How many characters it has, as the server counts them.
    pub fn length(&self) -> usize {
        self.text.trim().encode_utf16().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &str) -> Draft {
        Draft { text: text.into(), id: Some("m-1".into()), ..Draft::default() }
    }

    #[test]
    fn what_could_not_be_sent_comes_back_and_loses_nothing() {
        let mut now = Draft::default();
        now.take_back(written("Karte leer"));
        assert_eq!(now, written("Karte leer"), "unchanged it is the same Meldung, under the same id");
        now.text = "Etwas Neues".into();
        now.take_back(written("Karte leer"));
        assert_eq!((now.text.as_str(), now.id), ("Karte leer\n\nEtwas Neues", None));
    }

    #[test]
    fn an_error_message_begins_a_report_and_takes_nothing_from_one() {
        let mut now = Draft::default();
        now.quote("Geht nicht");
        assert_eq!(now.text, "Geht nicht\n");
        now.quote("Geht wieder nicht");
        assert_eq!(now.text, "Geht wieder nicht\n", "nothing was added to the first one");
        now.text.push_str("beim Teilen");
        now.quote("Noch etwas");
        assert_eq!(now.text, "Geht wieder nicht\nbeim Teilen", "what somebody wrote stays");
        let mut left = Draft::default();
        left.quote("Geht nicht");
        left.unquote();
        assert_eq!(left, Draft::default(), "left as it was, it is no draft");
    }

    #[test]
    fn where_it_hurts_is_enough_for_a_fault() {
        let mut now = Draft { bereich: Some(Bereich::Abgleich), ..Draft::default() };
        assert!(now.ready());
        now.idee = true;
        assert!(!now.ready() && now.where_it_hurts().is_none(), "an idea needs words, and hurts nowhere");
        now.text = "x".repeat(MAX_TEXT + 1);
        assert!(!now.ready());
        let mut later = Draft { text: "Etwas Neues".into(), ..Draft::default() };
        later.take_back(Draft { bereich: Some(Bereich::Abgleich), ..Draft::default() });
        assert_eq!((later.text.as_str(), later.bereich), ("Etwas Neues", Some(Bereich::Abgleich)));
        // and it is something: neither what comes back nor an error message replaces it
        let mut begun = Draft { bereich: Some(Bereich::Lauf), ..Draft::default() };
        begun.take_back(written("Karte leer"));
        assert_eq!((begun.text.as_str(), begun.bereich), ("Karte leer", Some(Bereich::Lauf)));
        let back = Draft { bereich: Some(Bereich::Lauf), id: Some("m-1".into()), ..Draft::default() };
        let mut now = back.clone();
        now.quote("Geht nicht");
        assert_eq!(now, back);
    }

    #[test]
    fn a_log_that_was_left_out_stays_out() {
        let mut now = Draft { text: "Etwas Neues".into(), ..Draft::default() };
        now.take_back(Draft { log: Some(false), ..written("Karte leer") });
        assert!(!now.with_log(true));
        let mut now = Draft { text: "Etwas Neues".into(), log: Some(false), ..Draft::default() };
        now.take_back(Draft { log: Some(true), ..written("Karte leer") });
        assert!(!now.with_log(true));
        let mut now = Draft { text: "Etwas Neues".into(), log: Some(true), ..Draft::default() };
        now.take_back(Draft { log: Some(false), ..written("Karte leer") });
        assert!(!now.with_log(true), "chosen for the new one, it would go along with the old one");
    }

    #[test]
    fn a_picture_is_enough_for_a_fault_and_is_not_lost() {
        let picture = Draft { bild: Some("/9j/".into()), ..Draft::default() };
        assert!(picture.ready() && !Draft { idee: true, ..picture.clone() }.ready());
        let mut now = picture.clone();
        now.take_back(written("Karte leer"));
        assert_eq!((now.text.as_str(), now.bild), ("Karte leer", picture.bild.clone()));
        let picture = Draft { bereich: Some(Bereich::Lauf), log: Some(false), ..picture };
        let mut now = picture.clone();
        now.quote("Geht nicht");
        assert!(!now.with_log(true) && now.bereich == Some(Bereich::Lauf), "an error message changes nothing they chose");
        assert_eq!((now.text.as_str(), &now.bild), ("Geht nicht\n", &picture.bild), "the words of an error message come to it");
        now.unquote();
        assert_eq!(now, picture);
        assert!(now.is_worth_keeping() && !Draft { bereich: Some(Bereich::Lauf), ..Draft::default() }.is_worth_keeping());
    }

    #[test]
    fn while_a_picture_is_made_small_nothing_is_sent_without_it() {
        let now = Draft { text: "Karte leer".into(), picking: true, ..Draft::default() };
        assert!(!now.ready() && Draft { picking: false, ..now }.ready());
        assert!(!Draft { picking: true, ..Draft::default() }.is_blank(), "it would arrive in nothing");
    }

    #[test]
    fn the_log_goes_along_only_when_chosen() {
        let mut now = Draft::default();
        assert_eq!((now.with_log(false), now.with_log(true)), (false, true));
        now.log = Some(true);
        assert!(now.with_log(false));
        now.idee = true;
        assert!(!now.with_log(true), "an idea has none");
        now = Draft { log: Some(false), ..Draft::default() };
        assert!(!now.with_log(true));
    }

    #[test]
    fn what_came_back_and_was_changed_is_another_meldung() {
        let mut now = written("Karte leer");
        now.change(|d| d.text.push('!'));
        assert_eq!(now.id, None, "the server would keep the old words under the old id");
    }
}
