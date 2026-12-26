//! What a device holds of a Lauf, when who may see it changes: told at once while it is connected, and found out when it comes back.
mod rig;

use fm_domain::{Body, Caller, Join, LaufId, LaufIn, Status};
use fm_testkit::*;
use rig::Rig;

fn l1() -> LaufId {
    LaufId::new("l1")
}
fn start(join: Join) -> Body {
    Body::RunStart { run: LaufIn { id: l1(), blatt: blatt("a1"), persons: 2, join, sonder: false, at: None } }
}
fn open_to(join: Join) -> Body {
    Body::RunUpdate { id: l1(), persons: None, join: Some(join), paused: None, at: None }
}
fn holds(rig: &Rig) -> bool {
    rig.device.world().laeufe.contains_key(&l1())
}
/// Anna does this, while the phone is connected or away.
fn happens(rig: &mut Rig, body: Body, away: bool) {
    done_by(rig, &anna(), body, away);
}
fn done_by(rig: &mut Rig, who: &Caller, body: Body, away: bool) {
    if away {
        rig.drop_connection();
    }
    rig.other(who, body);
    rig.beat();
    if away {
        rig.tick(60_000);
    }
    rig.bring();
    assert!(rig.device.is_live());
}
fn both_ways(who: Caller, test: impl Fn(Rig, bool)) {
    for away in [false, true] {
        test(Rig::live(who.clone()), away);
    }
}

#[test]
fn a_lauf_made_private_goes_from_the_devices_of_the_others_and_comes_back() {
    both_ways(lead(), |mut rig, away| {
        happens(&mut rig, start(Join::Team), away);
        assert!(holds(&rig));
        happens(&mut rig, open_to(Join::Privat), away);
        assert!(!holds(&rig), "away: {away}");
        happens(&mut rig, open_to(Join::Team), away);
        assert!(holds(&rig));
        happens(&mut rig, open_to(Join::Privat), away);
        happens(&mut rig, Body::RunEnd { id: l1(), at: None }, away);
        assert!(holds(&rig), "ended, it is part of how far the Aktion is");
        // gone on with: it is private again
        happens(&mut rig, Body::RunResume { id: l1(), at: None }, away);
        assert!(!holds(&rig), "away: {away}");
    });
}

/// That there is a private Lauf costs the others nothing: no word of it, and nobody starts over.
#[test]
fn nobody_else_hears_of_a_private_lauf() {
    let mut rig = Rig::live(lead());
    rig.other(&anna(), start(Join::Privat));
    rig.beat();
    assert!(!holds(&rig) && !rig.wants_snapshot && rig.device.is_live());
    // anna is out with it: that she is there shows, where does not
    rig.channel.connect(&rig.server, 101, anna(), rig.now);
    for msg in [fm_protocol::ClientMsg::Subscribe { since: None }, fm_protocol::ClientMsg::Presence { lauf: Some(l1()) }] {
        rig.channel.frame(&mut rig.server, 101, fm_protocol::ClientFrame::new(msg), rig.now);
    }
    rig.beat();
    let online: Vec<_> = rig.device.online().iter().map(|o| (o.principal.as_str(), o.lauf.is_some())).collect();
    assert_eq!(online, [("lea", false), ("anna", false)]);
}

#[test]
fn a_lauf_open_to_all_brings_the_gebiet_to_the_other_gruppen_and_takes_it_along() {
    both_ways(ben(), |mut rig, away| {
        happens(&mut rig, start(Join::Team), away);
        assert!(!holds(&rig));
        happens(&mut rig, open_to(Join::Alle), away);
        rig.open("a1");
        assert!(holds(&rig) && rig.device.sheet(&blatt("a1")).is_some(), "away: {away}");
        rig.mark("a1", 1, Status::Completed);
        rig.tick(4_000);
        rig.beat();
        assert_eq!(rig.stored("a1", 1), Some(Status::Completed));
        happens(&mut rig, Body::RunEnd { id: l1(), at: None }, away);
        assert!(holds(&rig) && rig.device.sheet(&blatt("a1")).is_none(), "away: {away}");
    });
}

/// The server says so by itself: a device need not find out from what it holds.
#[test]
fn who_comes_or_goes_with_a_lauf_starts_over() {
    let mut rig = Rig::live(ben());
    let mut after = |body: Body| {
        let since = rig.server.head();
        rig.other(&anna(), body);
        rig.beat();
        matches!(rig.server.catchup(&ben(), since, 100, rig.now), Ok(fm_protocol::Catchup::Resync { .. }))
    };
    assert!(!after(start(Join::Team)) && after(open_to(Join::Alle)) && after(Body::RunEnd { id: l1(), at: None }));
}

/// The Lauf ends while a house is still on its way: it was done in time.
#[test]
fn the_last_houses_of_the_other_gruppen_are_kept() {
    both_ways(ben(), |mut rig, away| {
        happens(&mut rig, start(Join::Alle), away);
        rig.open("a1");
        if away {
            rig.drop_connection();
        }
        rig.mark("a1", 1, Status::Completed);
        rig.now += 500;
        rig.other(&anna(), Body::RunEnd { id: l1(), at: None });
        rig.beat();
        rig.tick(60_000);
        rig.bring();
        rig.tick(4_000);
        rig.beat();
        assert_eq!(rig.stored("a1", 1), Some(Status::Completed), "away: {away}");
        assert!(rig.told.is_empty(), "{:?}", rig.told);
    });
}

#[test]
fn who_is_out_shows_as_soon_as_the_lauf_is_opened() {
    let mut rig = Rig::live(lead());
    rig.other(&anna(), start(Join::Privat));
    rig.beat();
    rig.channel.connect(&rig.server, 101, anna(), rig.now);
    for msg in [fm_protocol::ClientMsg::Subscribe { since: None }, fm_protocol::ClientMsg::Presence { lauf: Some(l1()) }] {
        rig.channel.frame(&mut rig.server, 101, fm_protocol::ClientFrame::new(msg), rig.now);
    }
    rig.beat();
    let with_it = |rig: &Rig| rig.device.online().iter().any(|o| o.principal == "anna" && o.lauf.is_some());
    assert!(!with_it(&rig));
    rig.other(&anna(), open_to(Join::Team));
    rig.beat();
    assert!(with_it(&rig));
}

/// What no Gruppe collects in is the Helpers' and not known to the Gruppen. Given to one, it is on everybody's map, with the Läufe it had.
#[test]
fn a_gebiet_that_comes_into_sight_brings_its_ended_laeufe() {
    both_ways(ben(), |mut rig, away| {
        let given = collected_by(area("h", fm_domain::Art::Abholen, None, None, square(0, 2), 1), "nord");
        rig.other(&admin(), Body::RunStart { run: LaufIn { id: l1(), blatt: blatt("h"), persons: 2, join: Join::Team, sonder: false, at: None } });
        rig.other(&admin(), Body::RunEnd { id: l1(), at: None });
        rig.beat();
        assert!(!holds(&rig));
        done_by(&mut rig, &admin(), given, away);
        assert!(holds(&rig), "away: {away}");
    });
}

/// The same, and it was deleted before the device came back: what it had is shown as to everybody else.
#[test]
fn a_gebiet_that_came_into_sight_and_was_deleted_meanwhile_brings_them_too() {
    let mut rig = Rig::live(ben());
    rig.other(&admin(), Body::RunStart { run: LaufIn { id: l1(), blatt: blatt("h1"), persons: 2, join: Join::Team, sonder: false, at: None } });
    rig.other(&admin(), Body::RunEnd { id: l1(), at: None });
    rig.beat();
    rig.drop_connection();
    rig.other(&admin(), collected_by(area("h1", fm_domain::Art::Abholen, None, Some("h"), inner(0, 2, 0), 1), "nord"));
    rig.other(&admin(), Body::GebietRemove { id: gebiet("h1"), base_rev: 2 });
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    assert_eq!(rig.snapshot().expect("ben may").world.laeufe.contains_key(&l1()), holds(&rig));
    assert!(holds(&rig));
}

/// A Lauf open to all let ben into a Gebiet of the others. While he is away it ends, and the Gebiet is deleted.
#[test]
fn a_gebiet_one_was_let_into_goes_when_it_is_deleted() {
    let mut rig = Rig::live(ben());
    rig.other(&admin(), Body::RunStart { run: LaufIn { id: l1(), blatt: blatt("h1"), persons: 2, join: Join::Alle, sonder: false, at: None } });
    rig.beat();
    rig.bring();
    let there = |rig: &Rig| rig.device.world().gebiet(&gebiet("h1")).is_some();
    assert!(holds(&rig) && there(&rig));
    rig.drop_connection();
    rig.other(&admin(), Body::RunEnd { id: l1(), at: None });
    rig.other(&admin(), Body::GebietRemove { id: gebiet("h1"), base_rev: 1 });
    rig.beat();
    rig.tick(60_000);
    rig.bring();
    assert!(!holds(&rig) && !there(&rig));
}
