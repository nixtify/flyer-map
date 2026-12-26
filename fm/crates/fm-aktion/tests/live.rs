//! The live channel: each device is told what it may know and nothing else, a sender gets its answers once they are stored, and a device that
//! lost sight of something starts over.
use fm_aktion::{Aktion, Channel, Config, ConnState, MemJournal, Out};
use fm_domain::{Art, Body, Caller, Frame, Limits, Status};
use fm_protocol::{ClientFrame, ClientMsg, ProtocolError, ServerMsg};
use fm_rights::{AccessSet, Grant, Role, Scope};
use fm_testkit::*;

fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

struct Live {
    aktion: Aktion<MemJournal>,
    channel: Channel,
    cid: u64,
}

const ADMIN: u64 = 1;
const ANNA: u64 = 2;
const BEN: u64 = 3;
const HUGO: u64 = 4;

/// Who is told to be in which Lauf, in short: `anna@l1`.
fn in_lauf(out: &[Out], id: u64) -> String {
    out.iter()
        .filter_map(|o| match o {
            Out::Send(to, ServerMsg::Presence { online }) if *to == id => {
                Some(online.iter().filter_map(|o| o.lauf.as_ref().map(|l| format!("{}@{}", o.principal, l.as_str()))).collect::<Vec<_>>().join(" "))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a device was told, in short.
fn told(out: &[Out], id: u64) -> String {
    let short = |msg: &ServerMsg| match msg {
        ServerMsg::Hello { .. } => "hello".into(),
        ServerMsg::Entries { entries, .. } => format!("entries[{}]", entries.iter().map(|e| e.event.kind()).collect::<Vec<_>>().join(" ")),
        ServerMsg::Answers { answers, .. } => {
            format!("answers[{}]", answers.iter().map(|a| if a.verdict.is_accepted() { "ok" } else { "no" }).collect::<Vec<_>>().join(" "))
        }
        ServerMsg::Resync { .. } => "resync".into(),
        ServerMsg::Presence { online } => format!("presence[{}]", online.iter().map(|o| o.principal.as_str()).collect::<Vec<_>>().join(" ")),
        ServerMsg::Progress { tallies } => format!("progress[{}]", tallies.keys().map(|b| b.to_string()).collect::<Vec<_>>().join(" ")),
        ServerMsg::Pace { .. } => "pace".into(),
        ServerMsg::Error { code } => format!("error[{code:?}]"),
    };
    out.iter()
        .filter_map(|o| match o {
            Out::Send(to, msg) if *to == id => Some(short(msg)),
            Out::Close(to) if *to == id => Some("closed".into()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl Live {
    /// The furnished Aktion with the admin, anna, ben and hugo connected and subscribed.
    fn new() -> Live {
        let mut aktion = Aktion::open(MemJournal::default(), frame(), Config::default()).expect("open");
        for (i, body) in furniture().into_iter().enumerate() {
            aktion.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
        }
        aktion.commit();
        let mut live = Live { aktion, channel: Channel::new(4_000), cid: 0 };
        for (id, who) in [(ADMIN, admin()), (ANNA, anna()), (BEN, ben()), (HUGO, helper("hugo"))] {
            assert_eq!(told(&live.channel.connect(&live.aktion, id, who, NOW), id), "hello");
            live.say(id, ClientMsg::Subscribe { since: None });
        }
        live.commit();
        live
    }
    fn say(&mut self, id: u64, msg: ClientMsg) -> Vec<Out> {
        self.channel.frame(&mut self.aktion, id, ClientFrame::new(msg), NOW)
    }
    fn send(&mut self, id: u64, body: Body) {
        self.cid += 1;
        let out = self.say(id, ClientMsg::Commands { commands: vec![command(&format!("c{}", self.cid), body)] });
        assert!(out.is_empty(), "nothing is said before the beat is stored");
    }
    fn commit(&mut self) -> Vec<Out> {
        self.channel.commit(&mut self.aktion, NOW)
    }
}

fn one(g: &str, n: usize) -> Body {
    marks(g, vec![mark(house(n), Status::Completed, stamp(NOW, "x"))])
}

#[test]
fn each_device_is_told_what_it_may_know() {
    let mut live = Live::new();
    live.send(ANNA, one("a1", 1));
    live.send(BEN, one("a2", 1));
    live.send(BEN, one("a1", 2));
    live.send(ADMIN, area("a3", Art::Austeilen, None, None, square(2, 0), 0));
    live.send(ADMIN, one("h1", 1));
    let out = live.commit();
    assert_eq!(told(&out, ADMIN), "answers[ok ok], entries[mark-set lauf-set mark-set lauf-set gebiet-set mark-set], progress[a1 a2 a3 a3!e h1]");
    assert_eq!(
        told(&out, ANNA),
        "answers[ok], entries[mark-set lauf-set gebiet-set], progress[a1 a2 a3 a3!e]",
        "her mark, the new outline and how far all are; not ben's marks, nothing of Abholen"
    );
    assert_eq!(told(&out, BEN), "answers[ok no], entries[mark-set lauf-set gebiet-set], progress[a1 a2 a3 a3!e]");
    assert_eq!(
        told(&out, HUGO),
        "entries[gebiet-set mark-set], progress[a1 a2 a3 a3!e h1]",
        "a Helper may collect in every Gebiet, and hears of the distributing only how far it is"
    );
    let quiet = live.commit();
    assert!(quiet.is_empty(), "nothing happened, nothing is said");
}

/// That a Lauf ended is told to all who know the Gebiet, who was in it only to those who read there (in the live entries as in what is fetched).
#[test]
fn who_ended_a_lauf_is_told_to_those_who_read_there() {
    let mut live = Live::new();
    live.send(ANNA, run_start("l1", "a1"));
    live.commit();
    live.send(ANNA, Body::RunEnd { id: fm_domain::LaufId::new("l1"), at: None });
    let out = live.commit();
    let names = |id: u64| {
        let mine = out.iter().filter_map(|o| match o {
            Out::Send(to, ServerMsg::Entries { entries, .. }) if *to == id && !entries.is_empty() => Some(entries),
            _ => None,
        });
        mine.map(|e| serde_json::to_string(e).expect("json").contains(&format!("\"{}\"", anna().principal))).collect::<Vec<_>>()
    };
    assert_eq!((names(ANNA), names(BEN)), (vec![true], vec![false]));
}

#[test]
fn whoever_sees_more_or_less_than_before_starts_over_and_nobody_else_does() {
    let mut live = Live::new();
    live.send(ADMIN, area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 1));
    let out = live.commit();
    assert_eq!(told(&out, ANNA), "resync", "a1 was her Gruppe's: she may no longer read it");
    assert_eq!(told(&out, BEN), "resync", "ben gains it, and with it things he was never told (a Lauf in it, how far it is)");
    assert_eq!(told(&out, ADMIN), "answers[ok], entries[gebiet-set], progress[a1 a1!e]");
    assert_eq!(told(&out, HUGO), "entries[gebiet-set], progress[a1 a1!e]", "who distributes there is nothing to him: he keeps what he has");
    live.send(ADMIN, one("a1", 1));
    let out = live.commit();
    assert_eq!((told(&out, ANNA), told(&out, BEN)), ("entries[], progress[a1]".into(), "entries[mark-set lauf-set], progress[a1]".into()));
}

#[test]
fn a_device_that_comes_back_gets_what_it_missed_or_is_told_to_start_over() {
    let mut live = Live::new();
    let head = live.aktion.head();
    live.channel.disconnect(ANNA);
    live.send(BEN, one("a2", 1));
    live.send(ADMIN, one("a1", 1));
    live.commit();
    live.send(ADMIN, one("a1", 2));
    assert_eq!(told(&live.channel.connect(&live.aktion, ANNA, anna(), NOW), ANNA), "hello");
    let back = live.say(ANNA, ClientMsg::Subscribe { since: Some(head) });
    assert_eq!(told(&back, ANNA), "entries[mark-set lauf-set], progress[a1 a1!e a2 a2!e]", "what is stored; ben's mark is not hers to see");
    assert_eq!(told(&back, ADMIN), "", "the open beat goes on: whoever comes back costs no row");
    let out = live.commit();
    assert_eq!(told(&out, ANNA), "entries[mark-set lauf-set], progress[a1], presence[admin anna ben hugo]", "the rest comes with it, and nothing is missing");
    assert_eq!(told(&out, ADMIN), "answers[ok], entries[mark-set lauf-set], progress[a1], presence[admin anna ben hugo]");
    assert_eq!(told(&live.say(ANNA, ClientMsg::Subscribe { since: Some(head + 99) }), ANNA), "resync", "a position that never was");
}

#[test]
fn an_open_beat_that_changes_rights_is_stored_before_anybody_catches_up() {
    let mut live = Live::new();
    let head = live.aktion.head();
    live.send(ADMIN, area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 1));
    let back = live.say(ANNA, ClientMsg::Subscribe { since: Some(head) });
    assert!(!live.aktion.has_open(), "stored first");
    assert!(told(&back, ANNA).starts_with("resync"), "a1 is not her Gruppe's any more: {}", told(&back, ANNA));
}

#[test]
fn how_far_a_gebiet_is_is_told_as_it_is_stored() {
    let mut live = Live::new();
    let houses = |out: &[Out]| {
        out.iter().rev().find_map(|o| match o {
            Out::Send(ANNA, ServerMsg::Progress { tallies }) => tallies.get(&blatt("a1")).map(|t| t.houses),
            _ => None,
        })
    };
    let head = live.aktion.head();
    live.send(ADMIN, one("a1", 1));
    assert_eq!(houses(&live.say(ANNA, ClientMsg::Subscribe { since: Some(head) })), Some([0; 4]), "the mark may never be stored: nobody is told of it");
    assert_eq!(houses(&live.commit()), Some([0, 1, 0, 0]));
}

#[test]
fn what_a_lost_beat_did_does_not_decide_who_hears_how_far_it_is() {
    let mut live = Live::new();
    // (with a Lauf under way the deletion would move rights, and be stored before Anna is let in)
    live.send(ADMIN, Body::RunEnd { id: fm_domain::LaufId::new("da-a1"), at: None });
    live.commit();
    let (head, base_rev) = (live.aktion.head(), live.aktion.world().gebiete[&gebiet("a1")].value.rev);
    live.send(ADMIN, Body::GebietRemove { id: gebiet("a1"), base_rev });
    live.say(ANNA, ClientMsg::Subscribe { since: Some(head) });
    live.aktion.journal_mut().fail_in = Some((1, fm_aktion::Fault::Failed("test".into())));
    live.commit();
    live.send(ADMIN, run_start("l1", "a1"));
    live.send(ADMIN, marks("a1", vec![fm_testkit::in_lauf("l1", mark(house(1), Status::Completed, stamp(NOW, "x")))]));
    assert!(told(&live.commit(), ANNA).contains("progress[a1]"), "it was never deleted");
}

/// The storage fails for longer: the beat is lost, and the state can only be read again with the next command.
#[test]
fn whoever_loses_sight_right_after_an_outage_is_told_to_start_over() {
    let mut live = Live::new();
    let (head, base_rev) = (live.aktion.head(), live.aktion.world().gebiete[&gebiet("a1")].value.rev);
    // (and Anna comes back while the lost beat had deleted it: what she was seen to see then is no measure)
    live.send(ADMIN, Body::GebietRemove { id: gebiet("a1"), base_rev });
    live.say(ANNA, ClientMsg::Subscribe { since: Some(head) });
    live.aktion.journal_mut().down = true;
    live.commit();
    live.aktion.journal_mut().down = false;
    live.send(ADMIN, area("a1", Art::Austeilen, Some("sued"), None, square(0, 0), 1));
    let out = live.commit();
    assert!(told(&out, ANNA).contains("resync") && told(&out, BEN).contains("resync"), "a1 went from one Gruppe to the other: {}", told(&out, ANNA));
}

#[test]
fn who_may_not_enter_is_turned_away_and_who_loses_access_is_closed() {
    let mut live = Live::new();
    assert_eq!(told(&live.channel.connect(&live.aktion, 9, stranger(), NOW), 9), "error[Forbidden], closed");
    assert_eq!(
        told(&live.channel.frame(&mut live.aktion, ANNA, ClientFrame { v: 6, msg: ClientMsg::Subscribe { since: None } }, NOW), ANNA),
        "error[Version], closed"
    );
    assert_eq!(live.channel.len(), 3);
    // ben is removed from the Aktion: every connection of his is closed
    live.channel.connect(&live.aktion, 7, ben(), NOW);
    assert_eq!(told(&live.channel.kick("ben", None), BEN), "error[Forbidden], closed");
    assert_eq!(live.channel.len(), 2);
    // a guest whose access runs out is closed by the next sweep
    let scope = Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe("nord") };
    let guest = Caller::new("gast", AccessSet::new(vec![Grant::new(Role::Member, scope).until(NOW + 1_000)]));
    live.channel.connect(&live.aktion, 8, guest, NOW);
    assert!(live.channel.sweep(&live.aktion, NOW + 999).is_empty());
    assert_eq!(told(&live.channel.sweep(&live.aktion, NOW + 1_000), 8), "error[Forbidden], closed");
    let _ = ProtocolError::Slow;
}

#[test]
fn presence_is_told_when_it_changes_and_the_channel_survives_a_sleep_of_the_server() {
    let mut live = Live::new();
    // (a Lauf in the Gebiet of the Gruppe sued, so that the marks below in a1 do not count for it)
    live.send(ADMIN, run_start("l1", "a2"));
    live.commit();
    live.say(BEN, ClientMsg::Presence { lauf: Some(fm_domain::LaufId::new("l1")) });
    assert_eq!(told(&live.commit(), HUGO), "presence[admin anna ben hugo]");
    assert!(live.commit().is_empty());
    // the host kept one state per socket; after a sleep the channel is the same
    let kept: Vec<(u64, ConnState)> = [(ADMIN, admin()), (ANNA, anna())]
        .into_iter()
        .map(|(id, who)| (id, ConnState { principal: who.principal, access: who.access, subscribed: true, lauf: None }))
        .collect();
    let stored = serde_json::to_string(&kept[1].1).expect("a state is small JSON");
    assert!(stored.len() < 400, "it fits with a socket: {} bytes", stored.len());
    live.channel = Channel::restore(&live.aktion, 4_000, kept, NOW);
    live.send(ADMIN, one("a1", 5));
    let out = live.commit();
    assert_eq!(told(&out, ANNA), "entries[mark-set lauf-set], progress[a1]");
    assert_eq!(told(&out, BEN), "", "ben's socket was not among those kept");
}

/// Who is out with a Lauf is what the rules allow (FEATURES.md N5): a Lauf that is not there or not the person's is not told, and a Lauf that
/// ends has nobody in it any more.
#[test]
fn only_who_may_be_in_a_lauf_is_told_to_be_in_it() {
    let mut live = Live::new();
    let l1 = || Some(fm_domain::LaufId::new("l1"));
    live.say(ANNA, ClientMsg::Presence { lauf: l1() });
    assert_eq!(told(&live.commit(), ADMIN), "", "no such Lauf: nothing to tell");
    live.send(ADMIN, run_start("l1", "a1"));
    live.commit();
    live.say(ANNA, ClientMsg::Presence { lauf: l1() });
    live.say(BEN, ClientMsg::Presence { lauf: l1() });
    live.say(HUGO, ClientMsg::Presence { lauf: l1() });
    assert_eq!(in_lauf(&live.commit(), ADMIN), "anna@l1", "ben is of another Gruppe, hugo does not see Austeilen");
    live.send(ADMIN, Body::RunEnd { id: fm_domain::LaufId::new("l1"), at: None });
    let out = live.commit();
    assert_eq!(told(&out, ADMIN), "answers[ok], entries[lauf-ended], presence[admin anna ben hugo]");
    assert_eq!(in_lauf(&out, ADMIN), "", "an ended Lauf has nobody in it");
    assert!(out.iter().any(|o| matches!(o, Out::Store(id, state) if *id == ANNA && state.lauf.is_none())), "and the socket's state says so");
}
