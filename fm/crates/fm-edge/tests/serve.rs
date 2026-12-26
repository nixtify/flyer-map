//! The HTTP surface of the Durable Object, against the real Aktion and live channel in memory.
use fm_aktion::{Aktion, Channel, Config, MemJournal, Out};
use fm_domain::{Frame, Limits};
use fm_edge::serve::{part, serve, Part};
use fm_protocol::{ClientFrame, ClientMsg, ServerMsg};
use fm_testkit::*;
use serde_json::{json, Value};

fn open() -> (Aktion<MemJournal>, Channel) {
    let frame = Frame { org: org(), aktion: aktion(), limits: Limits::default() };
    (Aktion::open(MemJournal::default(), frame, Config::default()).unwrap(), Channel::new(4_000))
}

fn body(commands: Vec<fm_domain::Body>) -> Vec<u8> {
    let commands: Vec<_> = commands.into_iter().enumerate().map(|(i, b)| command(&format!("c{i}"), b)).collect();
    json!({ "commands": commands }).to_string().into_bytes()
}

fn mark_in(n: usize, status: fm_domain::Status, t: u64) -> fm_domain::MarkIn {
    fm_domain::MarkIn { key: house(n), status, op: stamp(NOW + t, "anna"), lauf: out_in("a1"), nachtrag: false }
}

fn parse(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn the_paths_the_edge_forwards_to() {
    assert_eq!(part("/push"), Some(Part::Push));
    assert_eq!(part("/snapshot"), Some(Part::Snapshot));
    assert_eq!(part("/marks?gebiet=a1"), Some(Part::Sheet(blatt("a1"))));
    assert_eq!(part("/catchup?x=1&since=17"), Some(Part::Catchup(17)));
    assert_eq!(part("/guest?lauf=l1"), Some(Part::Guest(fm_domain::LaufId::new("l1"))));
    assert_eq!(part("/join?lauf=l1"), Some(Part::Join(fm_domain::LaufId::new("l1"))));
    for bad in ["/guest", "/join", "/marks", "/marks?gebiet=", "/catchup?since=x", "/live", "/"] {
        assert_eq!(part(bad), None, "{bad}");
    }
}

#[test]
fn a_push_is_answered_once_stored_and_the_sockets_hear_it() {
    let (mut a, mut ch) = open();
    // a subscribed device of another person
    let _ = ch.connect(&a, 1, lead(), NOW);
    let _ = ch.frame(&mut a, 1, ClientFrame::new(ClientMsg::Subscribe { since: None }), NOW);
    let served = serve(&mut a, &mut ch, &admin(), Part::Push, &body(furniture()), NOW);
    assert_eq!(served.status, 200);
    let answer = parse(&served.body);
    assert_eq!(answer["answers"].as_array().unwrap().len(), furniture().len());
    assert!(answer["answers"].as_array().unwrap().iter().all(|a| a["verdict"]["t"] == "accepted"), "{answer}");
    assert_eq!(answer["head"].as_u64(), Some(a.head()));
    // with the Läufe of this push she comes to see Gebiete: told to start over, and from then on told what happens
    assert!(served.outs.iter().any(|o| matches!(o, Out::Send(1, ServerMsg::Resync { .. }))), "the socket is told");
    let one = marks("a1", vec![mark_in(1, fm_domain::Status::Completed, 1)]);
    let one = json!({ "commands": [command("m", one)] }).to_string().into_bytes();
    let marked = serve(&mut a, &mut ch, &admin(), Part::Push, &one, NOW);
    assert!(marked.outs.iter().any(|o| matches!(o, Out::Send(1, ServerMsg::Entries { entries, .. }) if !entries.is_empty())), "the socket is told");
    // the snapshot and a sheet, cut to who asks
    let snap = parse(&serve(&mut a, &mut ch, &anna(), Part::Snapshot, b"", NOW).body);
    assert!(snap["world"]["gebiete"].get("a2").is_some(), "Anna sees the outline of every Gebiet of her world");
    assert!(snap["world"]["gebiete"].get("h1").is_none(), "but not those of Abholen");
    assert!(snap["tallies"].get("a1").is_some() && snap["tallies"].get("a2").is_some() && snap["tallies"].get("h1").is_none(), "and how far they are");
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Sheet(blatt("a2")), b"", NOW).status, 403, "the marks of another Gruppe are not hers to read");
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Sheet(blatt("h1")), b"", NOW).status, 404, "of Abholen she does not even learn");
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Sheet(blatt("a1")), b"", NOW).status, 200);
    let since = parse(&serve(&mut a, &mut ch, &anna(), Part::Catchup(0), b"", NOW).body);
    assert_eq!(since["t"], "entries");
}

#[test]
fn what_is_refused_says_why_and_changes_nothing() {
    let (mut a, mut ch) = open();
    assert_eq!(serve(&mut a, &mut ch, &admin(), Part::Push, b"{", NOW).status, 400);
    let many: Vec<_> = (0..101).map(|i| new_gruppe(&format!("g{i}"))).collect();
    assert_eq!(serve(&mut a, &mut ch, &admin(), Part::Push, &body(many), NOW).status, 413);
    assert_eq!(serve(&mut a, &mut ch, &stranger(), Part::Push, &body(furniture()), NOW).status, 403);
    assert_eq!(serve(&mut a, &mut ch, &stranger(), Part::Snapshot, b"", NOW).status, 403);
    assert_eq!(a.head(), 0, "nothing was stored");
    // a refused command inside an accepted push is answered as refused
    let answer = parse(&serve(&mut a, &mut ch, &anna(), Part::Push, &body(vec![new_gruppe("x")]), NOW).body);
    assert_eq!(answer["answers"][0]["verdict"]["t"], "rejected");
}

#[test]
fn a_read_while_a_beat_is_open_is_answered_and_only_the_world_costs_a_row() {
    let (mut a, mut ch) = open();
    assert_eq!(serve(&mut a, &mut ch, &admin(), Part::Push, &body(furniture()), NOW).status, 200);
    // Anna marks over her socket; the beat stays open until its timer
    let _ = ch.connect(&a, 1, anna(), NOW);
    let head = a.head();
    let _ = ch.frame(&mut a, 1, ClientFrame::new(ClientMsg::Subscribe { since: Some(head) }), NOW);
    let mark = command("m1", fm_domain::Body::Marks { blatt: blatt("a1"), marks: vec![mark_in(1, fm_domain::Status::Completed, 1)] });
    let _ = ch.frame(&mut a, 1, ClientFrame::new(ClientMsg::Commands { commands: vec![mark] }), NOW);
    assert!(a.has_open(), "the mark waits for the beat");
    let rows = a.journal_mut().rows_written;
    // Lea opens the Gebiet meanwhile, and asks what happened
    let served = serve(&mut a, &mut ch, &lead(), Part::Sheet(blatt("a1")), b"", NOW + 10);
    assert_eq!(served.status, 200, "read at once, not 503");
    assert!(!String::from_utf8_lossy(&served.body).contains(house(1).as_str()) && served.outs.is_empty(), "what is not stored is not shown");
    assert_eq!(serve(&mut a, &mut ch, &lead(), Part::Catchup(0), b"", NOW + 20).status, 200);
    assert!(a.has_open() && a.journal_mut().rows_written == rows, "the beat is still open");
    // the world is read with everything in it: the beat is stored for it, and Anna hears her answer with that
    let served = serve(&mut a, &mut ch, &lead(), Part::Snapshot, b"", NOW + 30);
    assert!(served.status == 200 && !a.has_open());
    assert!(served.outs.iter().any(|o| matches!(o, Out::Send(1, ServerMsg::Answers { .. }))));
    let served = serve(&mut a, &mut ch, &lead(), Part::Sheet(blatt("a1")), b"", NOW + 40);
    assert!(String::from_utf8_lossy(&served.body).contains(house(1).as_str()), "now the sheet holds Anna's mark");
}

/// Nobody reads by a right that ended, though the beat it ended in is not stored yet.
#[test]
fn a_change_of_rights_is_stored_before_a_sheet_is_read() {
    let (mut a, mut ch) = open();
    serve(&mut a, &mut ch, &admin(), Part::Push, &body(furniture()), NOW);
    let _ = ch.connect(&a, 1, admin(), NOW);
    let away = command("m1", area("a1", fm_domain::Art::Austeilen, Some("sued"), None, square(0, 0), 1));
    let _ = ch.frame(&mut a, 1, ClientFrame::new(ClientMsg::Commands { commands: vec![away] }), NOW);
    assert!(a.has_open() && a.store_first(fm_aktion::Read::Stored));
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Sheet(blatt("a1")), b"", NOW + 10).status, 403);
    assert!(!a.has_open(), "stored first");
    assert_eq!(serve(&mut a, &mut ch, &ben(), Part::Sheet(blatt("a1")), b"", NOW + 20).status, 200, "it is Ben's Gruppe's now");
}

/// The directory asks for whoever made the link; the answer is the grant their guest joins with.
#[test]
fn whom_a_lauf_lets_in_is_the_akteurs_to_say() {
    let (mut a, mut ch) = open();
    serve(&mut a, &mut ch, &admin(), Part::Push, &body(furniture()), NOW);
    let start = json!({ "commands": [command("l", run_start("l1", "a1"))] }).to_string();
    serve(&mut a, &mut ch, &anna(), Part::Push, start.as_bytes(), NOW);
    let mut ask = |who: &fm_domain::Caller, lauf: &str| serve(&mut a, &mut ch, who, Part::Guest(fm_domain::LaufId::new(lauf)), b"", NOW);
    let given = ask(&anna(), "l1");
    assert_eq!(given.status, 200);
    let grant = guest("gast", &["l1"]).access.grants.remove(0).until(NOW + fm_rights::GUEST_MS);
    assert_eq!(serde_json::from_slice::<fm_rights::Grant>(&given.body).unwrap(), grant);
    assert_eq!((ask(&ben(), "l1").status, ask(&viewer(), "l1").status, ask(&anna(), "l9").status), (403, 403, 404));
}

/// Before a link makes somebody a guest, the directory asks whether they may be in the Lauf anyway.
#[test]
fn who_may_be_in_a_lauf_is_the_akteurs_to_say() {
    let (mut a, mut ch) = open();
    serve(&mut a, &mut ch, &admin(), Part::Push, &body(furniture()), NOW);
    let say = |cid: &str, what| json!({ "commands": [command(cid, what)] }).to_string().into_bytes();
    serve(&mut a, &mut ch, &anna(), Part::Push, &say("l", run_start("l1", "a1")), NOW);
    let l1 = || Part::Join(fm_domain::LaufId::new("l1"));
    assert_eq!(serve(&mut a, &mut ch, &anna(), l1(), b"", NOW).status, 200);
    assert_eq!(serve(&mut a, &mut ch, &ben(), l1(), b"", NOW).status, 403, "of another Gruppe");
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Join(fm_domain::LaufId::new("l9")), b"", NOW).status, 404);
    serve(&mut a, &mut ch, &anna(), Part::Push, &say("e", fm_domain::Body::RunEnd { id: fm_domain::LaufId::new("l1"), at: None }), NOW + 10);
    assert_ne!(serve(&mut a, &mut ch, &anna(), l1(), b"", NOW + 20).status, 200, "nobody after its end");
}

/// The answer rests on the world in memory: what is open there is stored before, or a lost beat would have let somebody in.
#[test]
fn whether_somebody_may_be_in_a_lauf_is_answered_from_what_is_stored() {
    let (mut a, mut ch) = open();
    serve(&mut a, &mut ch, &admin(), Part::Push, &body(furniture()), NOW);
    let _ = ch.connect(&a, 1, anna(), NOW);
    let _ = ch.frame(&mut a, 1, ClientFrame::new(ClientMsg::Commands { commands: vec![command("l", run_start("l1", "a1"))] }), NOW);
    assert!(a.has_open(), "the Lauf waits for the beat");
    assert_eq!(serve(&mut a, &mut ch, &anna(), Part::Join(fm_domain::LaufId::new("l1")), b"", NOW).status, 200);
    assert!(!a.has_open());
}

/// A guest whose Lauf ended has no channel any more and reads nothing, but what they did in it is still taken for a while.
#[test]
fn after_the_end_of_the_lauf_its_guest_pushes_and_reads_nothing() {
    let (mut a, mut ch) = open();
    serve(&mut a, &mut ch, &admin(), Part::Push, &body(furniture()), NOW);
    let say = |cid: &str, what| json!({ "commands": [command(cid, what)] }).to_string().into_bytes();
    serve(&mut a, &mut ch, &anna(), Part::Push, &say("l", run_start("l1", "a1")), NOW);
    serve(&mut a, &mut ch, &anna(), Part::Push, &say("e", fm_domain::Body::RunEnd { id: fm_domain::LaufId::new("l1"), at: None }), NOW + 10);
    let gast = guest("gast", &["l1"]);
    let late = say("m", marks("a1", vec![in_lauf("l1", mark_in(1, fm_domain::Status::Completed, 5))]));
    let served = serve(&mut a, &mut ch, &gast, Part::Push, &late, NOW + 1_000);
    let pushed: fm_protocol::Pushed = serde_json::from_slice(&served.body).unwrap();
    assert!(served.status == 200 && matches!(&pushed.answers[0].verdict, fm_domain::Verdict::Accepted { refused, .. } if refused.is_empty()));
    for closed in [Part::Snapshot, Part::Sheet(blatt("a1")), Part::Catchup(0)] {
        assert_eq!(serve(&mut a, &mut ch, &gast, closed, b"", NOW + 1_000).status, 403);
    }
    let mut past = gast.clone();
    past.access.grants[0].not_after = Some(NOW + 999);
    assert_eq!(serve(&mut a, &mut ch, &past, Part::Push, &late, NOW + 1_000).status, 403, "the access itself ran out");
    assert_eq!(serve(&mut a, &mut ch, &gast, Part::Push, &late, NOW + 11 + fm_domain::LATE_MS).status, 403);
}
