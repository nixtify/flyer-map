//! What the help says to whom. A question is there for who can do something with its answer: chosen by what the person may do, not by the name of
//! their role, so that a new role or right needs no change here. Pure, tested without a browser; the words are in `i18n/<language>/hilfe.ftl`.
use crate::{
    model::search::{strength, Fit},
    text::t,
};
use fm_rights::Capability;

/// What is known about the person who asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reader {
    /// Works with the tools, now or once a part is taken over.
    marks: bool,
    /// Has to take over a part before there is anything to mark.
    empty_handed: bool,
    runs: bool,
    collects: bool,
    draws: bool,
    manages: bool,
    invites: bool,
    /// Leads a Gruppe: names its Läufe, takes them back and deletes them.
    leads: bool,
    /// Opens a Lauf for people from outside: by a link, which is for who invites people.
    lets_in: bool,
    /// Came by the link of a Lauf: here until it ends.
    guest: bool,
    /// In a real Aktion with a server, not in the try-out.
    remote: bool,
    /// Works with a mouse (and then with a keyboard too), not with fingers.
    mouse: bool,
}

impl Reader {
    /// `holds`: does the person hold this capability somewhere in the Aktion? `collects`: is there anything for them to take over (the right alone does
    /// not say so)?
    pub fn of(holds: impl Fn(Capability) -> bool, collects: bool, guest: bool, remote: bool, mouse: bool) -> Reader {
        let marks = holds(Capability::Mark);
        Reader {
            marks: marks || collects,
            empty_handed: collects && !marks,
            runs: holds(Capability::StartRun),
            collects,
            draws: holds(Capability::DrawArea),
            manages: holds(Capability::ManageAktion),
            invites: holds(Capability::ManagePeople),
            leads: holds(Capability::ManageGroup),
            lets_in: [Capability::StartRun, Capability::LetIn, Capability::ManagePeople].into_iter().all(&holds),
            guest,
            remote,
            mouse,
        }
    }
}

/// Who a question is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum For {
    Anyone,
    Marks,
    /// Marks right away.
    Ready,
    EmptyHanded,
    /// Marks with fingers.
    Fingers,
    /// Marks with a mouse, and has keys.
    Mouse,
    Runs,
    Leads,
    LetsIn,
    Guest,
    Collects,
    Draws,
    Manages,
    Invites,
    /// Has somebody to ask, because they cannot invite themselves.
    Led,
    /// The same, and marks only in what somebody assigned.
    Assigned,
    /// The same, and can take something over themselves.
    TakesOver,
    Remote,
}

impl For {
    fn is(self, who: &Reader) -> bool {
        match self {
            For::Anyone => true,
            For::Marks => who.marks,
            For::Ready => who.marks && !who.empty_handed,
            For::EmptyHanded => who.empty_handed,
            For::Fingers => who.marks && !who.mouse,
            For::Mouse => who.marks && who.mouse,
            For::Runs => who.runs,
            For::Leads => who.leads,
            For::LetsIn => who.lets_in,
            For::Guest => who.guest,
            For::Collects => who.collects,
            For::Draws => who.draws,
            For::Manages => who.manages,
            For::Invites => who.invites,
            For::Led => !who.invites,
            For::Assigned => !who.invites && !who.collects,
            For::TakesOver => !who.invites && who.collects,
            For::Remote => who.remote,
        }
    }
}

/// The groups of questions, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Marking,
    Runs,
    Collecting,
    Notes,
    Map,
    Leading,
    App,
}

impl Part {
    pub fn name(self) -> String {
        match self {
            Part::Marking => t().hilfe_teil_markieren(),
            Part::Runs => t().hilfe_teil_laeufe(),
            Part::Collecting => t().hilfe_teil_abholen(),
            Part::Notes => t().hilfe_teil_hinweise(),
            Part::Map => t().hilfe_teil_karte(),
            Part::Leading => t().hilfe_teil_leitung(),
            Part::App => t().hilfe_teil_app(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topic {
    pub part: Part,
    whom: For,
    pub question: String,
    pub answer: String,
    /// More words it is found by (not shown).
    also: String,
}

/// Every question there is, part by part.
fn all() -> Vec<Topic> {
    macro_rules! topic {
        ($part:ident, $whom:ident, $question:ident, $answer:ident, $also:ident) => {
            Topic { part: Part::$part, whom: For::$whom, question: t().$question(), answer: t().$answer(), also: t().$also() }
        };
    }
    vec![
        topic!(Marking, Ready, hilfe_anfangen, hilfe_anfangen_antwort, hilfe_anfangen_auch),
        topic!(Marking, EmptyHanded, hilfe_anfangen, hilfe_anfangen_abholen, hilfe_anfangen_auch),
        topic!(Marking, Anyone, hilfe_status, hilfe_status_antwort, hilfe_status_auch),
        topic!(Marking, Anyone, hilfe_fortschritt, hilfe_fortschritt_antwort, hilfe_fortschritt_auch),
        topic!(Marking, Marks, hilfe_tippen, hilfe_tippen_antwort, hilfe_tippen_auch),
        topic!(Marking, Marks, hilfe_viele, hilfe_viele_antwort, hilfe_viele_auch),
        topic!(Marking, Fingers, hilfe_bewegen, hilfe_bewegen_antwort, hilfe_bewegen_auch),
        topic!(Marking, Mouse, hilfe_bewegen, hilfe_bewegen_maus, hilfe_bewegen_auch),
        topic!(Marking, Marks, hilfe_strich, hilfe_strich_antwort, hilfe_strich_auch),
        topic!(Marking, Marks, hilfe_zuruecknehmen, hilfe_zuruecknehmen_antwort, hilfe_zuruecknehmen_auch),
        topic!(Marking, Marks, hilfe_doppelt, hilfe_doppelt_antwort, hilfe_doppelt_auch),
        topic!(Marking, Assigned, hilfe_gesperrt, hilfe_gesperrt_antwort, hilfe_gesperrt_auch),
        topic!(Marking, TakesOver, hilfe_gesperrt, hilfe_gesperrt_abholen, hilfe_gesperrt_auch),
        topic!(Runs, Anyone, hilfe_lauf, hilfe_lauf_antwort, hilfe_lauf_auch),
        topic!(Runs, Runs, hilfe_lauf_starten, hilfe_lauf_starten_antwort, hilfe_lauf_starten_auch),
        topic!(Runs, LetsIn, hilfe_lauf_gaeste, hilfe_lauf_gaeste_antwort, hilfe_lauf_gaeste_auch),
        topic!(Runs, Runs, hilfe_lauf_beenden, hilfe_lauf_beenden_antwort, hilfe_lauf_beenden_auch),
        topic!(Runs, Leads, hilfe_lauf_bearbeiten, hilfe_lauf_bearbeiten_antwort, hilfe_lauf_bearbeiten_auch),
        topic!(Runs, Guest, hilfe_gast, hilfe_gast_antwort, hilfe_gast_auch),
        topic!(Collecting, Collects, hilfe_abholen, hilfe_abholen_antwort, hilfe_abholen_auch),
        topic!(Collecting, Collects, hilfe_abholen_fertig, hilfe_abholen_fertig_antwort, hilfe_abholen_fertig_auch),
        topic!(Notes, Marks, hilfe_notiz, hilfe_notiz_antwort, hilfe_notiz_auch),
        topic!(Notes, Marks, hilfe_notizen, hilfe_notizen_antwort, hilfe_notizen_auch),
        topic!(Notes, Marks, hilfe_sonder, hilfe_sonder_antwort, hilfe_sonder_auch),
        topic!(Map, Anyone, hilfe_adresse, hilfe_adresse_antwort, hilfe_adresse_auch),
        topic!(Map, Anyone, hilfe_standort, hilfe_standort_antwort, hilfe_standort_auch),
        topic!(Map, Anyone, hilfe_knoepfe, hilfe_knoepfe_antwort, hilfe_knoepfe_auch),
        topic!(Leading, Draws, hilfe_gebiet_anlegen, hilfe_gebiet_anlegen_antwort, hilfe_gebiet_anlegen_auch),
        topic!(Leading, Draws, hilfe_gebiet_aendern, hilfe_gebiet_aendern_antwort, hilfe_gebiet_aendern_auch),
        topic!(Leading, Draws, hilfe_kartendaten, hilfe_kartendaten_antwort, hilfe_kartendaten_auch),
        topic!(Leading, Manages, hilfe_gruppe, hilfe_gruppe_antwort, hilfe_gruppe_auch),
        topic!(Leading, Invites, hilfe_einladen, hilfe_einladen_antwort, hilfe_einladen_auch),
        topic!(Leading, Invites, hilfe_link_erneuern, hilfe_link_erneuern_antwort, hilfe_link_erneuern_auch),
        topic!(Leading, Invites, hilfe_entziehen, hilfe_entziehen_antwort, hilfe_entziehen_auch),
        topic!(Leading, Invites, hilfe_wer_was, hilfe_wer_was_antwort, hilfe_wer_was_auch),
        topic!(Leading, Led, hilfe_dazuholen, hilfe_dazuholen_antwort, hilfe_dazuholen_auch),
        topic!(Leading, Manages, hilfe_vorlage, hilfe_vorlage_antwort, hilfe_vorlage_auch),
        topic!(App, Remote, hilfe_netz, hilfe_netz_antwort, hilfe_netz_auch),
        topic!(App, Remote, hilfe_melden, hilfe_melden_antwort, hilfe_melden_auch),
        topic!(App, Remote, hilfe_updates, hilfe_updates_antwort, hilfe_updates_auch),
        topic!(App, Anyone, hilfe_aussehen, hilfe_aussehen_antwort, hilfe_aussehen_auch),
        topic!(App, Remote, hilfe_abmelden, hilfe_abmelden_antwort, hilfe_abmelden_auch),
        topic!(App, Mouse, hilfe_tasten, hilfe_tasten_antwort, hilfe_tasten_auch),
    ]
}

/// The questions for this person.
pub fn fitting(who: &Reader) -> Vec<Topic> {
    all().into_iter().filter(|x| x.whom.is(who)).collect()
}

/// Those that fit the words, the ones that ask for it before the ones that only mention it. With a slip of the finger only when nothing
/// has the words as they were typed.
pub fn found(topics: &[Topic], query: &str) -> Vec<Topic> {
    let hits = |least: Fit| {
        let asks = move |x: &&Topic| strength(&format!("{} {}", x.question, x.also), query) <= least;
        let says = move |x: &&Topic| !asks(x) && strength(&format!("{} {} {}", x.question, x.also, x.answer), query) <= least;
        topics.iter().filter(asks).chain(topics.iter().filter(says)).cloned().collect::<Vec<_>>()
    };
    let exact = hits(Fit::Inside);
    if exact.is_empty() {
        hits(Fit::Slip)
    } else {
        exact
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_rights::Role;

    fn as_role(role: Role) -> Reader {
        // (a Helper is invited into the Aktion: what they may there, before anything is taken over)
        Reader::of(|c| role.capabilities_at(1).contains(&c), matches!(role, Role::Owner | Role::Admin | Role::Helper), role == Role::Guest, true, false)
    }

    fn asked(who: Reader) -> Vec<String> {
        fitting(&who).into_iter().map(|x| x.question).collect()
    }

    #[test]
    fn everybody_gets_the_questions_for_what_they_may_do() {
        let (draw, invite, join) = (t().hilfe_gebiet_anlegen(), t().hilfe_einladen(), t().hilfe_dazuholen());
        let (edit, renew) = (t().hilfe_lauf_bearbeiten(), t().hilfe_link_erneuern());
        let (mark, run, take, stay) = (t().hilfe_tippen(), t().hilfe_lauf_starten(), t().hilfe_abholen(), t().hilfe_gast());
        let table = [
            (Role::Admin, vec![&draw, &invite, &mark, &run, &take, &edit, &renew], vec![&join, &stay]),
            (Role::Lead, vec![&draw, &invite, &mark, &run, &edit, &renew], vec![&join, &take, &stay]),
            (Role::Member, vec![&mark, &run, &join], vec![&draw, &invite, &take, &stay, &edit, &renew]),
            (Role::Helper, vec![&mark, &take, &join], vec![&draw, &invite, &run, &stay]),
            (Role::Viewer, vec![&join], vec![&draw, &invite, &mark, &run, &take, &stay]),
            (Role::Guest, vec![&mark, &stay], vec![&draw, &invite, &run, &take]),
        ];
        for (role, there, not) in table {
            let asked = asked(as_role(role));
            for q in there {
                assert!(asked.contains(q), "{role:?} misses {q}");
            }
            for q in not {
                assert!(!asked.contains(q), "{role:?} cannot do anything with {q}");
            }
        }
    }

    /// The switch „Läufe berichtigen“ lets a Member correct times and people, not name, take back or delete: that button they do not have.
    #[test]
    fn a_member_who_corrects_times_is_not_sent_to_a_button_that_is_not_there() {
        let holds = |c| c == Capability::EditEnded || Role::Member.capabilities_at(1).contains(&c);
        assert!(!asked(Reader::of(holds, false, false, true, false)).contains(&t().hilfe_lauf_bearbeiten()));
    }

    /// (when a Gebiet to collect in is given to their Gruppe: `fm_domain::judge::takes_over`)
    #[test]
    fn a_member_with_something_to_take_over_reads_how() {
        let who = Reader { collects: true, ..as_role(Role::Member) };
        assert!(asked(who).contains(&t().hilfe_abholen()) && !asked(who).contains(&t().hilfe_einladen()));
    }

    #[test]
    fn the_try_out_and_a_phone_are_not_told_what_they_do_not_have() {
        let who = as_role(Role::Admin);
        assert!(asked(who).contains(&t().hilfe_netz()) && !asked(who).contains(&t().hilfe_tasten()));
        assert!(!asked(Reader { remote: false, ..who }).contains(&t().hilfe_netz()));
        assert!(asked(Reader { mouse: true, ..who }).contains(&t().hilfe_tasten()));
    }

    #[test]
    fn one_question_has_one_answer_the_one_that_fits_the_person() {
        let answer = |who: &Reader, q: &str| {
            let mut fit: Vec<_> = fitting(who).into_iter().filter(|x| x.question == q).map(|x| x.answer).collect();
            assert!(fit.len() <= 1, "{q} is there {} times", fit.len());
            fit.pop()
        };
        for role in Role::ALL {
            for mouse in [false, true] {
                let who = Reader { mouse, ..as_role(role) };
                fitting(&who).iter().for_each(|x| assert!(answer(&who, &x.question).is_some()));
            }
        }
        // a Helper with nothing taken over has no button to start with, and does not need the lead to get going
        let helper = as_role(Role::Helper);
        assert_eq!(answer(&helper, &t().hilfe_anfangen()), Some(t().hilfe_anfangen_abholen()));
        assert_eq!(answer(&helper, &t().hilfe_gesperrt()), Some(t().hilfe_gesperrt_abholen()));
        // one who was invited into a single Gebiet may mark there right away
        let settled = Reader::of(|c| Role::Helper.capabilities_at(2).contains(&c), true, false, true, false);
        assert_eq!(answer(&settled, &t().hilfe_anfangen()), Some(t().hilfe_anfangen_antwort()));
        assert_eq!(answer(&settled, &t().hilfe_gesperrt()), Some(t().hilfe_gesperrt_abholen()));
        // a mouse draws at once where a finger moves the map
        let member = as_role(Role::Member);
        assert_eq!(answer(&member, &t().hilfe_bewegen()), Some(t().hilfe_bewegen_antwort()));
        assert_eq!(answer(&Reader { mouse: true, ..member }, &t().hilfe_bewegen()), Some(t().hilfe_bewegen_maus()));
    }

    #[test]
    fn each_part_stands_in_one_piece() {
        let mut parts: Vec<Part> = all().iter().map(|x| x.part).collect();
        parts.dedup();
        assert_eq!(parts, [Part::Marking, Part::Runs, Part::Collecting, Part::Notes, Part::Map, Part::Leading, Part::App]);
    }

    #[test]
    fn questions_are_found_by_what_people_say() {
        let topics = fitting(&as_role(Role::Admin));
        let first = |q: &str| found(&topics, q).first().map(|x| x.question.clone());
        assert_eq!(first("offline"), Some(t().hilfe_netz()));
        assert_eq!(first("rückgängig"), Some(t().hilfe_zuruecknehmen()));
        assert_eq!(first("gps"), Some(t().hilfe_standort()));
        assert_eq!(first("briefkasten voll"), Some(t().hilfe_notiz()));
        assert_eq!(first("ofline"), Some(t().hilfe_netz()), "a slip is forgiven");
        assert_eq!(found(&topics, "").len(), topics.len());
        assert!(found(&topics, "xylophon").is_empty());
        // the question about it before those that only mention it
        let run: Vec<bool> = found(&topics, "lauf").iter().map(|x| strength(&format!("{} {}", x.question, x.also), "lauf") <= Fit::Inside).collect();
        assert!(run.len() > 3 && run.contains(&false) && run.is_sorted_by(|a, b| a >= b), "{run:?}");
    }
}
