//! Rights that change while the app is open, away or closed, and what of them overtakes what.
mod rig;

use fm_client::Notice;
use fm_domain::{Action, Art, Body, Caller, GruppeIn, Reason, Status};
use fm_rights::{AccessSet, Capability};
use fm_testkit::*;
use rig::{Rig, PACE};

/// Her rights are changed: the server hangs up, and she goes on with what she has now.
#[test]
fn a_change_of_rights_reaches_the_connected_device_within_seconds() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.who = Caller::new("anna", viewer().access);
    let since = rig.now;
    let outs = rig.channel.kick("anna", None);
    rig.route(outs);
    while rig.device.may(Action::Mark, &gebiet("a1"), rig.now) || !rig.device.is_live() {
        rig.tick(500);
        rig.bring();
        assert!(rig.now - since <= 5_000, "not within five seconds");
    }
    assert!(rig.told.is_empty(), "she is not turned away: {:?}", rig.told);
    assert!(rig.device.sheet(&blatt("a1")).is_some(), "what she may still read is there");
}

/// The end of a right needs nobody to say so: what it showed goes from the screen, and with the last one the door is shut.
#[test]
fn a_right_that_runs_out_takes_what_it_showed_with_it() {
    let mut rig = Rig::new(anna());
    let end = rig.now + 60_000;
    let mut both = ben().access.grants;
    both.push(anna().access.grants[0].clone().until(end));
    both[0].not_after = Some(end + 60_000);
    rig.who = Caller::new("anna", AccessSet::new(both));
    rig.tick(0);
    rig.bring();
    rig.open("a1");
    assert!(rig.device.sheet(&blatt("a1")).is_some());
    rig.tick(59_000);
    assert!(!rig.wants_snapshot, "it still holds");
    rig.tick(1_000);
    rig.bring();
    assert!(rig.device.sheet(&blatt("a1")).is_none() && rig.told.is_empty());
    rig.tick(60_000);
    rig.bring();
    assert_eq!(rig.told, [Notice::Shut]);
}

/// The copy on the disk is from before her rights changed, and the app starts with the new ones: no word from the server says that they changed.
#[test]
fn a_copy_cut_by_rights_of_before_is_made_anew() {
    let mut rig = Rig::live(admin());
    rig.open("a1");
    rig.who = Caller::new("admin", ben().access);
    rig.restart();
    rig.tick(60_000);
    assert!(rig.wants_snapshot);
    rig.bring();
    assert!(rig.device.is_live() && rig.device.sheet(&blatt("a1")).is_none());
    rig.restart();
    rig.tick(60_000);
    assert!(!rig.wants_snapshot && rig.device.is_live(), "once");
}

/// An answer of before, overtaken by the news that her rights changed.
#[test]
fn a_snapshot_cut_by_rights_of_before_is_not_taken() {
    let mut rig = Rig::live(admin());
    let before = rig.snapshot().expect("a snapshot");
    rig.drop_connection();
    rig.who = Caller::new("admin", ben().access);
    rig.tick(60_000);
    let dos = rig.device.got_snapshot(before, rig.now);
    assert!(dos.is_empty() && !rig.device.is_live(), "not hers any more");
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.is_live() && !rig.device.may(Action::Read, &gebiet("a1"), rig.now));
}

/// Her rights changed and no word of it reached her channel: the snapshot shows it, and she comes back with the new ones instead of asking forever.
#[test]
fn rights_that_changed_unheard_do_not_leave_her_waiting() {
    let mut rig = Rig::live(anna());
    let mut more = anna().access.grants;
    more.extend(ben().access.grants);
    rig.who = Caller::new("anna", AccessSet::new(more));
    for (rev, gruppe) in ["sued", "nord"].into_iter().enumerate() {
        rig.other(&admin(), area("a9", fm_domain::Art::Austeilen, Some(gruppe), None, square(4, 4), rev as u64));
        rig.beat();
    }
    let since = rig.now;
    assert!(rig.wants_snapshot, "one that is hers only now");
    while !rig.device.is_live() || rig.device.me().access.grants.len() < 2 {
        rig.bring_once();
        rig.tick(500);
        assert!(rig.now - since < 10_000, "she waits");
    }
}

/// The door is shut and the one question got lost: it is asked again though no channel opens.
#[test]
fn whether_anything_is_left_is_asked_until_it_is_answered() {
    let mut rig = Rig::live(anna());
    rig.who = stranger();
    let outs = rig.channel.kick("anna", None);
    rig.route(outs);
    assert!(std::mem::take(&mut rig.wants_snapshot));
    for _ in 0..80 {
        rig.now += 500;
        let mut dos = rig.device.tick(rig.now);
        if dos.contains(&fm_client::Do::Connect) {
            dos.retain(|what| *what != fm_client::Do::Connect);
            let more = rig.device.disconnected(rig.now);
            rig.run(more);
        }
        rig.run(dos);
    }
    assert!(rig.wants_snapshot);
    rig.bring();
    assert_eq!(rig.told, [Notice::Shut]);
}

/// A no from before the Gebiet became hers, overtaken by the news that it did.
#[test]
fn a_sheet_refused_too_early_is_asked_for_again() {
    let mut rig = Rig::live(anna());
    let dos = rig.device.open(&blatt("a1"), rig.now);
    rig.run(dos);
    rig.wants_sheets.clear();
    let dos = rig.device.refused(Some(&blatt("a1")), &Reason::Forbidden { why: fm_domain::Why::OutOfScope }, rig.now);
    rig.run(dos);
    rig.tick(20_000);
    assert_eq!(rig.wants_sheets, [blatt("a1")]);
    rig.bring();
    assert!(rig.device.sheet(&blatt("a1")).is_some());
}

#[test]
fn the_hello_says_what_the_person_may_do_now() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.drop_connection();
    // while she was away she was made a Viewer
    rig.who = Caller::new("anna", viewer().access);
    rig.tick(60_000);
    assert!(rig.wants_snapshot, "other rights: nothing held is known to be hers to see");
    rig.bring();
    assert!(!rig.device.may(Action::Mark, &gebiet("a1"), rig.now) && rig.device.mark(&blatt("a1"), &[house(1)], Status::Completed, rig.now).is_err());
    // and then she was removed altogether
    rig.drop_connection();
    rig.who = stranger();
    rig.tick(60_000);
    assert!(rig.told.is_empty() && rig.wants_snapshot, "a door that is shut: what is left of the rights is what the snapshot answers");
    rig.bring();
    assert_eq!(rig.told, [Notice::Shut]);
    rig.tick(600_000);
    assert!(rig.conn.is_none() || !rig.device.is_live(), "it does not try again");
}

/// The browser does not say why no channel opens. If the last right went while the phone was offline, only the snapshot tells.
#[test]
fn a_door_shut_while_the_phone_was_away_is_found_out() {
    let mut rig = Rig::live(anna());
    rig.drop_connection();
    rig.who = stranger();
    for _ in 0..80 {
        rig.now += 500;
        let mut dos = rig.device.tick(rig.now);
        let tried = dos.contains(&fm_client::Do::Connect);
        dos.retain(|what| *what != fm_client::Do::Connect);
        rig.run(dos);
        if tried {
            let more = rig.device.disconnected(rig.now);
            rig.run(more);
        }
    }
    assert!(rig.wants_snapshot, "asked along with a try");
    rig.bring();
    assert_eq!(rig.told, [Notice::Shut]);
}

/// A channel that opens and leads nowhere is tried less and less often, like one that does not open; once the feed ran it starts over.
#[test]
fn what_leads_nowhere_is_tried_less_and_less() {
    let mut rig = Rig::live(anna());
    let tries = |rig: &mut Rig, greeted: bool, secs: u64| {
        let mut tries = 0;
        for _ in 0..secs {
            rig.now += 1_000;
            if rig.device.tick(rig.now).contains(&fm_client::Do::Connect) {
                tries += 1;
                if greeted {
                    let _ = rig.device.connected();
                }
                let _ = rig.device.disconnected(rig.now);
            }
        }
        tries
    };
    rig.drop_connection();
    let opened = tries(&mut rig, true, 300);
    assert!((6..=10).contains(&opened), "{opened} tries in five minutes");
    rig.tick(60_000);
    rig.bring();
    assert!(rig.device.is_live());
    rig.drop_connection();
    let after = tries(&mut rig, false, 10);
    assert!((3..=4).contains(&after), "{after} tries in the ten seconds after a new loss");
}

/// A try that failed asks whether the door is shut. When it is not, everything held stays, and nothing is fetched twice.
#[test]
fn a_try_that_failed_costs_nothing_of_what_is_held() {
    let mut rig = Rig::live(anna());
    rig.open("a1");
    rig.mark("a1", 1, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    rig.drop_connection();
    rig.now += 60_000;
    assert!(rig.device.tick(rig.now).contains(&fm_client::Do::Connect));
    let dos = rig.device.disconnected(rig.now);
    rig.run(dos);
    // the next one gets through, and the answer to the question comes after it, or before
    rig.tick(60_000);
    assert!(rig.device.is_live() && rig.wants_snapshot);
    rig.wants_snapshot = false;
    let snapshot = rig.snapshot().expect("let in");
    assert_eq!(rig.device.got_snapshot(snapshot, rig.now), [], "nothing to store, nothing to fetch again");
    assert_eq!(rig.device.sheet(&blatt("a1")).expect("kept").marks[&house(1)].status, Status::Completed);
    rig.tick(20_000);
    assert!(!rig.wants_snapshot, "answered: not asked again");
}

/// The channel let the person in again while the no to an earlier question was still on its way.
#[test]
fn a_no_from_before_the_person_was_let_in_again_shuts_nothing() {
    let mut rig = Rig::live(anna());
    rig.drop_connection();
    rig.now += 60_000;
    let _ = rig.device.tick(rig.now);
    let _ = rig.device.disconnected(rig.now);
    rig.tick(60_000);
    assert!(rig.device.is_live() && rig.wants_snapshot);
    let dos = rig.device.refused(None, &Reason::Forbidden { why: fm_domain::Why::NoGrant }, rig.now);
    assert!(dos.is_empty());
    rig.beat();
    rig.mark("a1", 1, Status::Completed);
    rig.tick(PACE);
    rig.beat();
    assert_eq!(rig.device.waiting(), 0, "the device goes on");
}

/// Whether taking over is anything for somebody: a Helper and who runs the Aktion take what is free; the Gruppen do not even see that, and have
/// something to take only once a Gebiet to collect in is given to them.
#[test]
fn taking_over_is_for_whom_there_is_something_to_take() {
    let takes = |who: Caller| {
        let rig = Rig::live(who);
        rig.device.takes_over(rig.now)
    };
    assert!(takes(helper("hugo")) && takes(admin()));
    assert!(!takes(lead()) && !takes(anna()) && !takes(viewer()));
    let mut rig = Rig::live(anna());
    let given = collected_by(area("h3", Art::Abholen, None, None, square(3, 3), 0), "nord");
    rig.other(&admin(), given);
    rig.beat();
    assert!(rig.device.takes_over(rig.now), "her Gruppe collects there");
}

/// What the lead switches off for the Gruppe is not held any more, though the grant is the same.
#[test]
fn what_is_switched_off_for_the_gruppe_is_not_held() {
    let mut rig = Rig::live(anna());
    assert!(rig.device.holds(Capability::StartRun, rig.now));
    let switched = GruppeIn { schalter: Some([(Capability::StartRun, false)].into()), ..GruppeIn::of(&rig.device.world().gruppen[&gruppe("nord")].value) };
    rig.other(&lead(), Body::Gruppe { gruppe: switched });
    rig.beat();
    assert!(!rig.device.holds(Capability::StartRun, rig.now) && rig.device.holds(Capability::Mark, rig.now));
}
