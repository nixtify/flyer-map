//! Who is connected stays so only as long as the directory says that their session lives and what they may do (a message that it has ended can be
//! lost).
use fm_aktion::{
    standing::{HOLDS_MS, HOLDS_UNANSWERED_MS},
    Aktion, Channel, Config, ConnState, MemJournal, Out,
};
use fm_domain::{Caller, Frame, Limits};
use fm_rights::{AccessSet, Grant, Role, Scope};
use fm_testkit::*;
use std::collections::BTreeMap;

const ANNA: u64 = 1;
const BEN: u64 = 2;

fn live(who: Vec<(u64, Caller)>) -> (Aktion<MemJournal>, Channel) {
    let frame = Frame { org: org(), aktion: aktion(), limits: Limits::default() };
    let mut aktion = Aktion::open(MemJournal::default(), frame, Config::default()).expect("open");
    for (i, body) in furniture().into_iter().enumerate() {
        aktion.submit(0, &admin(), command(&format!("f{i}"), body), NOW);
    }
    aktion.commit();
    let mut channel = Channel::new(4_000);
    for (id, who) in who {
        channel.connect(&aktion, id, who, NOW);
    }
    (aktion, channel)
}

fn both() -> (Aktion<MemJournal>, Channel) {
    live(vec![(ANNA, anna()), (BEN, ben())])
}

fn closed(out: &[Out]) -> Vec<u64> {
    out.iter().filter_map(|o| if let Out::Close(id) = o { Some(*id) } else { None }).collect()
}

fn says(anna: Option<AccessSet>, ben: Option<AccessSet>) -> BTreeMap<u64, Option<AccessSet>> {
    BTreeMap::from([(ANNA, anna), (BEN, ben)])
}

#[test]
fn the_directory_is_asked_once_in_a_while_and_not_with_every_frame() {
    let (_aktion, mut channel) = both();
    assert!(!channel.asks(NOW + HOLDS_MS - 1), "its word still holds");
    assert!(channel.asks(NOW + HOLDS_MS));
    assert!(!channel.asks(NOW + HOLDS_MS + 1), "it has just been asked");
    assert!(channel.asks(NOW + HOLDS_MS + 10_000), "and did not answer");
    channel.confirm(&says(Some(anna().access), Some(ben().access)), NOW + HOLDS_MS + 10_000);
    assert!(!channel.asks(NOW + 2 * HOLDS_MS + 9_999));
    assert!(channel.asks(NOW + 2 * HOLDS_MS + 10_000));
    assert!(!live(vec![]).1.asks(u64::MAX), "nobody is there");
}

#[test]
fn a_session_that_ended_and_rights_that_changed_close_the_connection() {
    let at = NOW + HOLDS_MS;
    let (_aktion, mut channel) = both();
    assert_eq!(closed(&channel.confirm(&says(Some(anna().access), None), at)), [BEN], "signed out");
    assert_eq!(closed(&channel.confirm(&says(Some(AccessSet::new(vec![])), None), at)), [ANNA], "nothing left that lets her in");
    let (_aktion, mut channel) = both();
    assert_eq!(closed(&channel.confirm(&says(Some(ben().access), Some(ben().access)), at)), [ANNA], "she may do something else now");
    let (_aktion, mut channel) = both();
    assert_eq!(closed(&channel.confirm(&BTreeMap::new(), at)), [ANNA, BEN], "who is not named is not known");
}

/// A grant that ran out is no longer named by the directory. What that means the rules say (`Channel::sweep`), with the time of the grant.
#[test]
fn a_grant_that_ran_out_is_not_a_change() {
    let (nord, sued) =
        (Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe("nord") }, Scope::Gruppe { org: org(), aktion: aktion(), gruppe: gruppe("sued") });
    let stays = Grant::new(Role::Member, nord);
    let both = AccessSet::new(vec![stays.clone(), Grant::new(Role::Member, sued).until(NOW + 1_000)]);
    let (_aktion, mut channel) = live(vec![(ANNA, Caller::new("gast", both))]);
    let says = BTreeMap::from([(ANNA, Some(AccessSet::new(vec![stays])))]);
    assert!(closed(&channel.confirm(&says, NOW + HOLDS_MS)).is_empty());
    assert_eq!(closed(&channel.confirm(&says, NOW + 999)), [ANNA], "it still counted, so somebody took it away");
}

#[test]
fn without_an_answer_the_last_word_holds_a_little_longer_and_then_nobody_is_served() {
    let (_aktion, mut channel) = both();
    assert!(channel.unanswered(NOW + HOLDS_UNANSWERED_MS - 1).is_empty());
    assert_eq!(closed(&channel.unanswered(NOW + HOLDS_UNANSWERED_MS)), [ANNA, BEN]);
}

#[test]
fn a_sleep_of_the_server_does_not_make_an_old_word_new() {
    let (aktion, mut channel) = both();
    let kept: Vec<(u64, ConnState)> = channel
        .confirm(&says(Some(anna().access), Some(ben().access)), NOW + 5)
        .into_iter()
        .filter_map(|o| if let Out::Store(id, state) = o { Some((id, state)) } else { None })
        .collect();
    assert!(!Channel::restore(&aktion, 4_000, kept.clone(), NOW + HOLDS_MS).asks(NOW + HOLDS_MS + 4));
    let mut woken = Channel::restore(&aktion, 4_000, kept.clone(), NOW + 86_400_000);
    assert!(woken.asks(NOW + 86_400_000));
    // a connection kept by a version that did not write this down yet
    let old: serde_json::Value = serde_json::json!({ "principal": "anna", "access": kept[0].1.access });
    let mut woken = Channel::restore(&aktion, 4_000, vec![(ANNA, serde_json::from_value(old).unwrap())], NOW);
    assert!(woken.asks(NOW), "nobody has said so yet");
}
