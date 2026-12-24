//! The guest of a Lauf with their phone: what they see of the Aktion, and that it is over with the Lauf.
mod rig;

use fm_client::Notice;
use fm_domain::{Body, Caller, LaufId, Status};
use fm_protocol::ServerMsg;
use fm_testkit::*;
use rig::{Rig, PACE};

/// The phone of `who` in the furnished Aktion, with a Lauf `l1` in `a1` and `l2` in `a2`, both open by link.
fn with_laeufe(who: Caller) -> Rig {
    let mut rig = Rig::new(who);
    rig.other(&anna(), link_lauf("l1", "a1"));
    rig.other(&ben(), link_lauf("l2", "a2"));
    rig.beat();
    rig.tick(0);
    rig.bring();
    assert!(rig.device.is_live());
    rig
}
fn end(id: &str) -> Body {
    Body::RunEnd { id: LaufId::new(id), at: None }
}

#[test]
fn a_guest_holds_the_gebiet_of_the_lauf_and_nothing_else() {
    let mut rig = with_laeufe(guest("gast", &["l1"]));
    let world = rig.device.world();
    assert_eq!(world.gebiete.keys().map(|g| g.as_str()).collect::<Vec<_>>(), ["a1"]);
    assert!(world.gruppen.is_empty() && world.laeufe.len() == 1);
    // nor is it told of anything else that happens
    rig.other(&admin(), new_gruppe("west"));
    rig.other(&admin(), area("a7", fm_domain::Art::Austeilen, Some("nord"), None, square(5, 5), 0));
    rig.beat();
    assert!(!rig.wants_snapshot && rig.device.world().gruppen.is_empty() && rig.device.world().gebiete.len() == 1);
    rig.open("a1");
    rig.mark("a1", 1, Status::Completed);
    rig.tick(4_000);
    rig.beat();
    assert_eq!(rig.stored("a1", 1), Some(Status::Completed));
}

#[test]
fn the_door_is_shut_when_the_lauf_ends() {
    let mut rig = with_laeufe(guest("gast", &["l1"]));
    rig.open("a1");
    rig.other(&anna(), end("l1"));
    rig.beat();
    assert!(rig.conn.is_none(), "disconnected with the beat the Lauf ended in");
    rig.bring();
    assert_eq!(rig.told, [Notice::Shut]);
    assert!(rig.device.mark(&blatt("a1"), &[house(1)], Status::Completed, rig.now).is_err(), "it would never be sent");
}

#[test]
fn what_was_seen_through_one_lauf_goes_with_it_and_comes_back() {
    let mut rig = with_laeufe(guest("gast", &["l1", "l2"]));
    rig.open("a1");
    rig.other(&anna(), end("l1"));
    rig.beat();
    rig.bring();
    assert!(rig.device.is_live() && rig.device.sheet(&blatt("a1")).is_none() && rig.device.world().gebiet(&gebiet("a1")).is_none());
    // it goes on while the phone is away: the Gebiet it was not told of is there again
    rig.drop_connection();
    rig.other(&anna(), Body::RunResume { id: LaufId::new("l1"), at: None });
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.world().gebiet(&gebiet("a1")).is_some());
    // and it ends while the phone is away
    rig.drop_connection();
    rig.other(&anna(), end("l1"));
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.is_live() && rig.device.world().gebiet(&gebiet("a1")).is_none() && rig.told.is_empty());
}

/// Who is there is for those who know the Aktion. A guest meets the people of the own Lauf.
#[test]
fn a_guest_meets_only_the_people_of_the_own_lauf() {
    let mut rig = with_laeufe(guest("gast", &["l1"]));
    for (id, who, lauf) in [(101, anna(), Some("l1")), (102, ben(), Some("l2")), (103, admin(), None)] {
        rig.channel.connect(&rig.server, id, who, rig.now);
        for msg in [fm_protocol::ClientMsg::Subscribe { since: None }, fm_protocol::ClientMsg::Presence { lauf: lauf.map(LaufId::new) }] {
            rig.channel.frame(&mut rig.server, id, fm_protocol::ClientFrame::new(msg), rig.now);
        }
    }
    let outs = rig.channel.commit(&mut rig.server, rig.now);
    let told = |id: u64| {
        let of = |o: &fm_aktion::Out| match o {
            fm_aktion::Out::Send(to, ServerMsg::Presence { online }) if *to == id => Some(online.iter().map(|o| o.principal.clone()).collect::<Vec<_>>()),
            _ => None,
        };
        outs.iter().find_map(of).expect("told who is there")
    };
    assert_eq!(told(rig.conn.expect("connected")), ["gast", "anna"]);
    assert_eq!(told(102).len(), 4);
}

/// Opening the Lauf by link shows at once here, but a link made before the server knows of it would be refused.
#[test]
fn a_link_is_offered_once_the_server_knows_the_lauf_is_open() {
    let mut rig = Rig::live(anna());
    let l1 = LaufId::new("l1");
    rig.other(&anna(), run_start("l1", "a1"));
    rig.beat();
    assert!(!rig.device.may_let_in(&l1, rig.now));
    let dos = rig.device.act(Body::RunUpdate { id: l1.clone(), persons: None, join: Some(fm_domain::Join::Link), paused: None, at: None }, rig.now).1;
    rig.run(dos);
    assert!(rig.device.may_let_in(&l1, rig.now) && !rig.device.lets_in_already(&l1, rig.now));
    rig.tick(PACE);
    rig.beat();
    assert!(rig.device.lets_in_already(&l1, rig.now));
    rig.other(&anna(), end("l1"));
    rig.beat();
    assert!(!rig.device.lets_in_already(&l1, rig.now));
}

/// Every house counted changes the Lauf, and so does one person more. That is no reason for its guests to start over.
#[test]
fn a_guest_catches_up_like_everybody_while_the_lauf_goes_on() {
    let mut rig = with_laeufe(guest("gast", &["l1"]));
    rig.open("a1");
    rig.drop_connection();
    let mark = fm_domain::MarkIn { lauf: Some(LaufId::new("l1")), ..mark(house(3), Status::Completed, stamp(rig.now, "anna")) };
    rig.other(&anna(), marks("a1", vec![mark]));
    rig.other(&anna(), Body::RunUpdate { id: LaufId::new("l1"), persons: Some(4), join: None, paused: None, at: None });
    rig.beat();
    rig.tick(60_000);
    assert!(rig.device.is_live() && !rig.wants_snapshot && rig.wants_sheets.is_empty());
    assert_eq!(rig.device.world().laeufe[&LaufId::new("l1")].houses, 1);
    assert!(rig.device.sheet(&blatt("a1")).expect("kept").marks.contains_key(&house(3)));
}

/// The guest was without a network when the Lauf ended. What they did before is handed in, then the door is shut; they are told what came too late.
#[test]
fn what_was_done_without_a_network_is_handed_in_after_the_end() {
    let mut rig = with_laeufe(guest("gast", &["l1"]));
    rig.open("a1");
    rig.drop_connection();
    rig.mark("a1", 1, Status::Completed);
    rig.now += 1_000;
    rig.other(&anna(), end("l1"));
    rig.beat();
    rig.now += 1_000;
    rig.mark("a1", 2, Status::Completed);
    // the app is started again in between
    rig.restart();
    rig.tick(60_000);
    rig.bring();
    assert!(rig.told.is_empty(), "not yet: something is still to be handed in");
    let lost = rig.pushes.pop().expect("handed in");
    rig.tick(14_000);
    assert!(rig.pushes.is_empty());
    rig.tick(1_000);
    assert_eq!(rig.pushes, [lost], "no answer came: again, the same");
    rig.push();
    assert_eq!((rig.stored("a1", 1), rig.stored("a1", 2)), (Some(Status::Completed), None));
    assert!(matches!(&rig.told[..], [Notice::Refused { reason: fm_domain::Reason::RunEnded, .. }, Notice::Shut]), "{:?}", rig.told);
    rig.tick(600_000);
    assert!(rig.pushes.is_empty() && rig.disk.0.inflight.is_empty());
}

#[test]
fn what_cannot_be_stored_is_handed_in_again_and_too_late_is_the_end_of_it() {
    let mut rig = with_laeufe(guest("gast", &["l1"]));
    rig.open("a1");
    rig.drop_connection();
    rig.mark("a1", 1, Status::Completed);
    rig.other(&anna(), end("l1"));
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    rig.server.journal_mut().fail_in = Some((1, fm_aktion::Fault::Failed("test".into())));
    rig.push();
    assert!(rig.told.is_empty() && rig.pushes.is_empty(), "after a while, not at once");
    rig.tick(15_000);
    assert_eq!(rig.pushes.len(), 1);
    rig.server.journal_mut().fail_in = Some((1, fm_aktion::Fault::Quota));
    rig.push();
    assert_eq!(rig.told, [Notice::Later]);
    rig.tick(60_000);
    assert!(rig.pushes.is_empty(), "the server has used up the day: much later");
    rig.tick(15 * 60_000);
    assert_eq!(rig.pushes.len(), 1);
    rig.told.clear();
    rig.now += fm_domain::LATE_MS;
    rig.push();
    assert_eq!(rig.told, [Notice::Shut]);
    rig.tick(600_000);
    assert!(rig.pushes.is_empty() && rig.stored("a1", 1).is_none());
}

/// More than one push holds: one after the other.
#[test]
fn everything_waiting_is_handed_in() {
    let mut rig = with_laeufe(guest("gast", &["l1"]));
    rig.open("a1");
    rig.drop_connection();
    for n in 0..150 {
        let (_, dos) = rig.device.note(None, &blatt("a1"), &house(n), None, "Klingel kaputt", None, false, rig.now).expect("may");
        rig.run(dos);
    }
    rig.now += 1;
    rig.other(&anna(), end("l1"));
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    rig.push();
    assert_eq!(rig.told, [Notice::Shut]);
    let page = rig.server.sheet(&admin(), &blatt("a1"), rig.now).expect("read").page().expect("readable");
    let mut sheet = fm_domain::Sheet::default();
    page.lay_over(&mut sheet);
    assert_eq!(sheet.notes.len(), 150);
}

/// Asked once whether anything is left to them here: it is, and that settles it.
#[test]
fn the_question_whether_the_door_is_shut_is_asked_until_it_is_answered() {
    let mut rig = Rig::live(anna());
    let dos = rig.device.frame(ServerMsg::Error { code: fm_protocol::ProtocolError::Forbidden }, rig.now);
    rig.run(dos);
    rig.wants_snapshot = false;
    rig.tick(15_000);
    assert!(rig.wants_snapshot, "no answer came");
    rig.bring();
    rig.tick(15_000);
    assert!(!rig.wants_snapshot);
}

/// The Lauf goes on at the very moment the door was shut, and a channel opened before that greets: nothing may be done that is never sent.
#[test]
fn a_late_greeting_opens_no_shut_door() {
    let mut rig = with_laeufe(guest("gast", &["l1"]));
    rig.open("a1");
    rig.other(&anna(), end("l1"));
    rig.beat();
    rig.bring();
    assert_eq!(rig.told, [Notice::Shut]);
    rig.other(&anna(), Body::RunResume { id: LaufId::new("l1"), at: None });
    rig.beat();
    rig.run(vec![fm_client::Do::Connect]);
    assert!(!rig.device.is_live() && rig.device.mark(&blatt("a1"), &[house(1)], Status::Completed, rig.now).is_err());
}
