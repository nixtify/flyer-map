//! The keeping: a beat is one stored row, answers come only once it is stored, a waking server has exactly what was stored, a failed write means
//! nothing happened, and the same command twice happens once. And the numbers the free plan of the host counts stay where they are.
use fm_aktion::{Aktion, Committed, Config, Fault, MemJournal, WORLD};
use fm_domain::{BlattId, Body, Caller, Frame, LaufId, Limits, Reason, Sheet, Status, Verdict};
use fm_protocol::Snapshot;
use fm_testkit::*;
use std::collections::BTreeMap;

fn frame() -> Frame {
    Frame { org: org(), aktion: aktion(), limits: Limits::default() }
}

struct Server {
    aktion: Aktion<MemJournal>,
    config: Config,
    cid: u64,
}

impl Server {
    fn with(config: Config) -> Server {
        Server { aktion: Aktion::open(MemJournal::default(), frame(), config.clone()).expect("open"), config, cid: 0 }
    }
    fn send(&mut self, who: &Caller, body: Body) {
        self.cid += 1;
        self.aktion.submit(self.cid, who, command(&format!("c{}", self.cid), body), NOW);
    }
    /// One beat with these commands; the verdicts in order.
    fn beat(&mut self, commands: Vec<(Caller, Body)>) -> Committed {
        for (who, body) in commands {
            self.send(&who, body);
        }
        self.aktion.commit()
    }
    fn furnished(config: Config) -> Server {
        let mut s = Server::with(config);
        let done = s.beat(furniture().into_iter().map(|b| (admin(), b)).collect());
        assert!(done.answers.iter().all(|(_, a)| a.verdict.is_accepted()) && done.fault.is_none());
        s
    }
    fn journal(&mut self) -> &mut MemJournal {
        self.aktion.journal_mut()
    }
    /// A second server waking on a copy of what is stored now.
    fn woken(&mut self) -> Aktion<MemJournal> {
        Aktion::open(self.journal().clone(), frame(), self.config.clone()).expect("wake")
    }
}

fn one(g: &str, n: usize, wall: u64) -> Body {
    marks(g, vec![mark(house(n), Status::Completed, stamp(wall, "anna"))])
}

/// Everything an admin can read: the world and every sheet.
fn all_of(aktion: &mut Aktion<MemJournal>) -> (Snapshot, BTreeMap<BlattId, Sheet>) {
    let snapshot = aktion.snapshot(&admin(), NOW).expect("snapshot");
    let mut sheets = BTreeMap::new();
    for id in snapshot.tallies.keys() {
        let mut sheet = Sheet::default();
        assert!(aktion.sheet(&admin(), id, NOW).expect("sheet").page().expect("readable").lay_over(&mut sheet));
        sheets.insert(id.clone(), sheet);
    }
    (snapshot, sheets)
}

#[test]
fn a_beat_is_one_row_however_many_people_and_marks_are_in_it() {
    let mut s = Server::furnished(Config::default());
    assert_eq!((s.journal().rows_written, s.aktion.head()), (1, 7), "seven commands of the furnishing: one row");
    let done = s.beat(vec![
        (anna(), marks("a1", (0..200).map(|n| mark(house(n), Status::Completed, stamp(NOW, "anna"))).collect())),
        (ben(), one("a2", 1, NOW)),
        (admin(), one("h1", 1, NOW)),
        (viewer(), one("a1", 999, NOW)),
    ]);
    assert_eq!(s.journal().rows_written, 2);
    assert_eq!((done.entries.len(), done.head, done.answers.len()), (202, 209, 4));
    assert!(matches!(done.answers[3].1.verdict, Verdict::Rejected { reason: Reason::Forbidden { .. } }));
    let quiet = s.beat(vec![(anna(), one("a1", 5, NOW)), (viewer(), one("a1", 5, NOW))]);
    assert_eq!((s.journal().rows_written, quiet.entries.len(), quiet.answers.len()), (2, 0, 2), "a beat that changes nothing is not stored");
}

#[test]
fn nothing_is_answered_before_it_is_stored_and_a_failed_write_means_it_did_not_happen() {
    let mut s = Server::furnished(Config::default());
    let before = all_of(&mut s.aktion);
    s.journal().fail_in = Some((1, Fault::Quota));
    let failed = s.beat(vec![(anna(), one("a1", 1, NOW)), (viewer(), one("a1", 2, NOW)), (anna(), one("a1", 1, NOW))]);
    assert_eq!(failed.fault, Some(Fault::Quota));
    let verdicts: Vec<_> = failed.answers.iter().map(|(_, a)| a.verdict.clone()).collect();
    assert_eq!(verdicts[0], Verdict::rejected(Reason::Quota), "the day's allowance is used up: the device keeps the edit and tries much later");
    assert_eq!(verdicts[1], verdicts[0], "a refusal judged by what the lost beat had done is none");
    assert_eq!(verdicts[2], verdicts[0], "nor is 'that is already so'");
    assert!(failed.entries.is_empty() && s.aktion.head() == 7);
    assert_eq!(all_of(&mut s.aktion), before, "the server forgot what it judged");
    s.journal().fail_in = Some((1, Fault::Failed("disk".into())));
    assert_eq!(s.beat(vec![(anna(), one("a1", 1, NOW))]).answers[0].1.verdict, Verdict::rejected(Reason::Storage));
    assert!(s.beat(vec![(anna(), one("a1", 1, NOW))]).answers[0].1.verdict.is_accepted(), "sent again, it happens");
    assert_eq!(s.aktion.head(), 8);
}

#[test]
fn a_waking_server_has_what_was_stored_and_reads_little_to_get_there() {
    let config = Config { save_every: 8, ..Config::default() };
    let mut s = Server::furnished(config);
    for round in 0..30u64 {
        s.beat(vec![(anna(), one("a1", (round % 11) as usize, NOW + round)), (admin(), one("h1", round as usize, NOW + round))]);
        if round == 13 {
            s.beat(vec![(lead(), run_start("l1", "a1"))]);
        }
        let mut woken = s.woken();
        assert_eq!(all_of(&mut woken), all_of(&mut s.aktion), "after beat {round}");
        assert_eq!((woken.head(), woken.floor()), (s.aktion.head(), s.aktion.floor()));
    }
    // an open beat is not stored: a server waking now knows nothing of it
    s.send(&anna(), one("a1", 500, NOW + 99));
    assert!(s.aktion.has_open() && s.aktion.snapshot(&admin(), NOW).is_err(), "nobody reads a state that is not stored");
    let mut woken = s.woken();
    s.aktion.commit();
    assert_ne!(all_of(&mut woken).1, all_of(&mut s.aktion).1);
    // before a long quiet the state is saved: waking then reads the world and nothing else
    s.aktion.rest().expect("rest");
    s.journal().rows_read = 0;
    let mut rested = s.woken();
    assert_eq!(rested.journal_mut().rows_read, 1, "the world; the slot after the last beat holds an older round or nothing");
    assert_eq!(all_of(&mut rested), all_of(&mut s.aktion));
}

#[test]
fn the_same_command_again_gets_the_same_answer_and_happens_once() {
    let mut s = Server::furnished(Config { save_every: 4, acks_kept: 6, ..Config::default() });
    let edit = || command("edit-1", area("a1", fm_domain::Art::Austeilen, Some("nord"), None, square(0, 0), 1));
    let rename = |name: &str| {
        let mut c = edit();
        if let Body::Gebiet { gebiet } = &mut c.body {
            gebiet.name = name.into();
        }
        c
    };
    s.aktion.submit(1, &lead(), rename("Altstadt"), NOW);
    s.aktion.submit(2, &lead(), rename("Altstadt"), NOW);
    let first = s.aktion.commit();
    assert!(first.answers[0].1.verdict.is_accepted() && first.answers[0].1 == first.answers[1].1 && first.entries.len() == 1, "twice in one beat");
    s.aktion.submit(3, &lead(), rename("Altstadt"), NOW);
    assert_eq!(s.aktion.commit().answers[0].1, first.answers[0].1, "in a later beat: not 'the revision is old', but the answer it got");
    let mut woken = s.woken();
    woken.submit(4, &lead(), rename("Altstadt"), NOW);
    assert_eq!(woken.commit().answers[0].1, first.answers[0].1, "and after the server slept");
    s.aktion.submit(5, &lead(), rename("Neustadt"), NOW);
    assert_eq!(s.aktion.commit().answers[0].1.verdict, Verdict::rejected(Reason::CidReused), "another command under the same id");
    s.aktion.submit(6, &anna(), rename("Altstadt"), NOW);
    assert!(matches!(s.aktion.commit().answers[0].1.verdict, Verdict::Rejected { reason: Reason::Forbidden { .. } }), "an id is one person's");
    assert_eq!(s.aktion.world().gebiete[&gebiet("a1")].value.rev, 2);
    // and within one beat too: the admin's id in anna's mouth is anna's command
    let group = |cid: &str| command(cid, new_gruppe("ost"));
    s.aktion.submit(10, &admin(), group("same"), NOW);
    s.aktion.submit(11, &anna(), group("same"), NOW);
    let both = s.aktion.commit();
    assert!(both.answers[0].1.verdict.is_accepted() && matches!(both.answers[1].1.verdict, Verdict::Rejected { reason: Reason::Forbidden { .. } }));
    // answers are not kept for ever; a mark sent again after that is simply stale
    s.aktion.submit(7, &anna(), command("m1", one("a1", 1, NOW)), NOW);
    s.aktion.commit();
    for n in 0..10 {
        s.beat(vec![(anna(), one("a1", 100 + n, NOW))]);
    }
    s.aktion.submit(8, &anna(), command("m1", one("a1", 1, NOW)), NOW);
    assert!(matches!(s.aktion.commit().answers[0].1.verdict, Verdict::Accepted { applied: 0, stale: 1, .. }));
}

#[test]
fn a_refusal_stands_also_when_the_command_comes_again() {
    let mut s = Server::furnished(Config::default());
    let hugo = helper("hugo");
    let take = || command("hugo-1", collect("l1", "h1"));
    // one Gebiet at a time, and he is out in h2
    s.beat(vec![(hugo.clone(), collect("l2", "h2"))]);
    s.aktion.submit(1, &hugo, take(), NOW);
    let no = s.aktion.commit().answers;
    assert_eq!(no[0].1.verdict, Verdict::rejected(Reason::Elsewhere));
    s.beat(vec![(hugo.clone(), release("h2"))]);
    // also after a beat that could not be stored, when the server reads its state again
    s.journal().fail_in = Some((1, Fault::Failed("disk".into())));
    assert!(s.beat(vec![(anna(), one("a1", 1, NOW))]).fault.is_some());
    let rows = s.journal().rows_written;
    s.aktion.submit(1, &hugo, take(), NOW);
    assert_eq!(s.aktion.commit().answers, no, "he could by now, but he was told no");
    assert_eq!(s.journal().rows_written, rows, "and that costs no row");
}

#[test]
fn a_phone_that_was_away_for_hours_still_gets_the_answer_it_missed() {
    let mut s = Server::furnished(Config::default());
    // lea starts a Lauf and marks; her phone loses the network before the answers come
    let sent = [command("lea-1", run_start("l1", "a1")), command("lea-2", one("a1", 1, NOW)), command("lea-3", new_name(1))];
    sent.iter().for_each(|c| s.aktion.submit(1, &lead(), c.clone(), NOW));
    let first = s.aktion.commit().answers;
    assert!(first.iter().all(|(_, a)| a.verdict.is_accepted()));
    // fifty others work on for hours: far more answers than are kept
    for beat in 0..60 {
        for phone in 0..50 {
            let mark = one("a2", phone, NOW + beat);
            s.aktion.submit(2, &ben(), command(&format!("p{phone}-{beat}"), mark), NOW);
        }
        s.aktion.commit();
    }
    for server in [&mut s.woken(), &mut s.aktion] {
        sent.iter().for_each(|c| server.submit(1, &lead(), c.clone(), NOW + 9_000));
        let again = server.commit();
        assert_eq!(again.answers, first, "the answers they got, not 'there is such a Lauf already'");
        assert!(again.entries.is_empty(), "and nothing happens twice");
    }
}

#[test]
fn a_phone_that_goes_on_sending_without_an_answer_still_gets_the_first() {
    let mut s = Server::furnished(Config::default());
    s.aktion.submit(1, &lead(), command("lea-1", run_start("l1", "a1")), NOW);
    let first = s.aktion.commit().answers;
    // 20 seconds go by before it asks again: five beats, in each of which it did something
    for beat in 2..7 {
        s.aktion.submit(1, &lead(), command(&format!("lea-{beat}"), one("a1", beat, NOW)), NOW);
        s.aktion.commit();
    }
    s.aktion.submit(1, &lead(), command("lea-1", run_start("l1", "a1")), NOW);
    assert_eq!(s.aktion.commit().answers, first);
}

/// `a1` gets another name, as somebody who saw revision `rev` of it asks.
fn new_name(rev: u64) -> Body {
    area("a1", fm_domain::Art::Austeilen, Some("nord"), None, square(0, 0), rev)
}

#[test]
fn storing_can_fail_at_any_point_and_sending_again_ends_where_it_would_have() {
    let script = |s: &mut Server| -> bool {
        let mut fine = true;
        for round in 0..12u64 {
            let mut commands = vec![(anna(), one("a1", (round % 5) as usize, NOW + round)), (admin(), one("h1", round as usize, NOW))];
            if round == 3 {
                commands.push((lead(), run_start("l1", "a1")));
            }
            // a device sends again until it has an answer that is not "could not store"
            for _ in 0..4 {
                let cids: Vec<u64> = (0..commands.len() as u64).map(|i| 1000 + round * 10 + i).collect();
                for ((who, body), cid) in commands.iter().zip(&cids) {
                    s.aktion.submit(*cid, who, command(&format!("r{cid}"), body.clone()), NOW);
                }
                let done = s.aktion.commit();
                fine &= done.fault.is_none();
                if done.fault.is_none() {
                    break;
                }
            }
        }
        if s.aktion.rest().is_err() {
            fine = false;
            s.aktion.rest().expect("the second try");
        }
        fine
    };
    let mut straight = Server::furnished(Config { save_every: 5, ..Config::default() });
    let furnished = straight.journal().calls;
    assert!(script(&mut straight));
    let calls = straight.journal().calls - furnished;
    let expected = all_of(&mut straight.aktion);
    let mut failures = 0;
    for nth in 1..=calls {
        let mut s = Server::furnished(Config { save_every: 5, ..Config::default() });
        s.journal().fail_in = Some((nth, Fault::Failed("injected".into())));
        failures += u64::from(!script(&mut s));
        assert!(s.journal().fail_in.is_none(), "the fault was reached (call {nth})");
        assert_eq!(all_of(&mut s.aktion), expected, "a fault at call {nth} of the storage");
        assert_eq!(all_of(&mut s.woken()), expected, "and what is stored is the same (call {nth})");
    }
    assert!(calls > 12 && failures == calls, "every one of the {calls} calls failed once and was felt ({failures})");
}

#[test]
fn what_the_free_plan_counts_stays_small() {
    // one person marking a house every beat, all day: a row per beat, and a save (the world and the one part that changed) every 32 beats
    let mut s = Server::furnished(Config::default());
    s.aktion.rest().expect("rest");
    let start = s.journal().rows_written;
    for n in 0..320 {
        s.beat(vec![(anna(), one("a1", n, NOW + n as u64))]);
    }
    assert_eq!(s.journal().rows_written - start, 320 + 10 * 2, "320 marks: 340 rows (the Akteur of 6 wrote four rows per mark)");
    // waking in the middle of work reads the world, the beats since the last save and the one sheet in use
    s.beat(vec![(anna(), one("a1", 999, NOW))]);
    s.journal().rows_read = 0;
    s.woken();
    assert_eq!(s.journal().rows_read, 0, "waking reads from its own copy");
    let mut copy = s.journal().clone();
    copy.rows_read = 0;
    let woken = Aktion::open(copy, frame(), Config::default()).expect("wake");
    assert_eq!(woken.into_journal().rows_read, 1 + 1 + 1, "the world, one beat, one part of one sheet");
    // a big Gebiet is cut into parts, and a mark rewrites one of them
    let mut big = Server::furnished(Config { part_bytes: 20_000, ..Config::default() });
    for chunk in 0..10 {
        big.beat(vec![(admin(), marks("a1", (0..500).map(|n| mark(house(chunk * 500 + n), Status::Completed, stamp(NOW, "adm"))).collect()))]);
    }
    big.aktion.rest().expect("rest");
    let parts = big.journal().blocks.keys().filter(|k| k.starts_with("s/a1/")).count();
    assert_eq!(parts, 32, "5000 marks at about 70 bytes in parts of about 20 kB");
    let before = big.journal().rows_written;
    big.beat(vec![(admin(), one("a1", 77, NOW + 5))]);
    big.aktion.rest().expect("rest");
    assert_eq!(big.journal().rows_written - before, 3, "the beat, the world, one part of 32");
    let sizes: Vec<usize> = big.journal().blocks.iter().filter(|(k, _)| k.starts_with("s/a1/")).map(|(_, v)| v.len()).collect();
    assert!(sizes.iter().all(|n| *n < 20_000), "no part is larger than asked for: {:?}", sizes.iter().max());
}

/// A world of version 9, in which hugo holds h1, wakes in this one. Whatever happens to the Gebiet next, a server that slept afterwards knows what the one
/// that stayed awake knows: the old words are not read a second time.
#[test]
fn a_world_of_before_is_brought_up_to_date_once() {
    let old = |running: Option<&str>| {
        let mut s = Server::furnished(Config::default());
        if let Some(id) = running {
            assert!(s.beat(vec![(admin(), run_start(id, "h1"))]).answers[0].1.verdict.is_accepted());
        }
        s.aktion.rest().expect("saved");
        let mut record: serde_json::Value = serde_json::from_slice(&s.journal().blocks[WORLD]).expect("json");
        record["world"]["gebiete"]["h1"]["value"]["collected"] = serde_json::json!({"by": "hugo", "at": NOW - 1000});
        if let Some(id) = running {
            record["world"]["laeufe"][id].as_object_mut().expect("a Lauf").remove("mit");
        }
        s.journal().blocks.insert(WORLD.into(), serde_json::to_vec(&record).expect("json"));
        s.aktion = s.woken();
        s
    };
    let renamed = match area("h1", fm_domain::Art::Abholen, None, Some("h"), square(0, 0), 1) {
        Body::Gebiet { gebiet } => gebiet,
        _ => unreachable!("an outline"),
    };
    let hugo = helper("hugo");
    // the Leitung changes the Gebiet, he marks after the server slept
    let mut s = old(None);
    let held = s.aktion.world().gebiet(&gebiet("h1")).expect("h1").clone();
    let input = fm_domain::GebietIn { name: "Neuer Name".into(), ring: held.ring, base_rev: held.rev, ..renamed };
    assert!(s.beat(vec![(admin(), Body::Gebiet { gebiet: input })]).answers[0].1.verdict.is_accepted());
    s.aktion = s.woken();
    assert!(s.beat(vec![(hugo.clone(), one("h1", 1, NOW))]).answers[0].1.verdict.is_accepted(), "he still holds it");
    // somebody's Lauf ran there already: he is at it, and when it ends no other begins
    for end in [release("h1"), fertig("h1", true)] {
        let mut s = old(Some("l"));
        assert_eq!(s.aktion.world().sammelt("hugo").map(|l| l.id.to_string()), Some("l".into()));
        assert!(s.beat(vec![(hugo.clone(), end)]).answers[0].1.verdict.is_accepted());
        assert!(s.aktion.world().sammelt("hugo").is_none());
        assert_eq!(s.woken().world(), s.aktion.world());
    }
}

#[test]
fn taking_a_whole_lauf_back_is_three_rows_and_survives_a_restart() {
    let mut s = Server::furnished(Config { part_bytes: 20_000, ..Config::default() });
    let (id, end) = (LaufId::new("l1"), Body::RunEnd { id: LaufId::new("l1"), at: None });
    s.beat(vec![(admin(), run_start("l1", "a1"))]);
    // (two houses are marked in no Lauf before, and a thousand in it)
    s.beat(vec![(admin(), marks("a1", (0..2).map(|n| mark(house(n), Status::Later, stamp(NOW - 9, "adm"))).collect()))]);
    for chunk in 0..2 {
        let in_it = |n: usize| in_lauf("l1", mark(house(chunk * 500 + n), Status::Completed, stamp(NOW, "adm")));
        s.beat(vec![(admin(), marks("a1", (0..500).map(in_it).collect()))]);
    }
    s.beat(vec![(admin(), end)]);
    s.aktion.rest().expect("rest");
    let parts = s.journal().blocks.keys().filter(|k| k.starts_with("s/a1/")).count() as u64;
    let rows = |s: &mut Server| s.journal().rows_written;
    let before = rows(&mut s);
    let back = s.beat(vec![(admin(), Body::RunWithdraw { id: id.clone(), gilt: false })]);
    assert_eq!(rows(&mut s) - before, 1, "the beat, however many houses");
    assert!(back.entries.len() <= 3, "the Lauf, the word about its marks, its count: {}", back.entries.len());
    let shown = all_of(&mut s.aktion);
    assert_eq!(shown.1[&blatt("a1")].tally().houses.iter().sum::<u32>(), 2);
    assert_eq!(all_of(&mut s.woken()), shown, "before it is saved");
    s.aktion.rest().expect("rest");
    assert!(parts > 2, "the sheet is in several parts: {parts}");
    assert_eq!(rows(&mut s) - before, 1 + 1 + 1, "then the world and the part the word stands in");
    assert_eq!(all_of(&mut s.woken()), shown, "and after");
    // thrown away for good
    let ended_at = s.aktion.world().laeufe[&id].ended_at;
    s.beat(vec![(admin(), Body::RunRemove { id, gilt: false, ended_at })]);
    let shown = all_of(&mut s.aktion);
    assert_eq!(shown.1[&blatt("a1")].marks.len(), 2);
    s.aktion.rest().expect("rest");
    assert_eq!(all_of(&mut s.woken()), shown);
}
