//! What a device holds of a Lauf, when who may see it changes: told at once while it is connected, and found out when it comes back.
mod rig;

use fm_domain::{Body, Caller, Join, LaufId, LaufIn, Status};
use fm_testkit::*;
use rig::Rig;

fn l1() -> LaufId {
    LaufId::new("l1")
}
fn start(join: Join) -> Body {
    Body::RunStart { run: LaufIn { id: l1(), blatt: blatt("a1"), persons: 2, join, at: None } }
}
fn open_to(join: Join) -> Body {
    Body::RunUpdate { id: l1(), persons: None, join: Some(join), paused: None, at: None }
}
fn holds(rig: &Rig) -> bool {
    rig.device.world().laeufe.contains_key(&l1())
}
/// Anna does this, while the phone is connected or away.
fn happens(rig: &mut Rig, body: Body, away: bool) {
    if away {
        rig.drop_connection();
    }
    rig.other(&anna(), body);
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
