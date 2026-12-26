//! The Läufe of the last days in the try-out Aktion, so that there is something to look back on (FEATURES.md W11). Each is opened, worked in and ended at
//! its own time through the server's front door, so its clock and its houses are what the rules make of them.
use crate::{
    furnish::{put, stamp, workers_of, Done},
    Local,
};
use fm_domain::{BlattId, Body, CollectIn, FertigIn, GebietId, Join, LaufId, LaufIn, MarkIn};

const MIN: u64 = 60_000;
const DAY: u64 = 24 * 60 * MIN;
/// How many houses a phone brings at once.
const CHUNK: usize = 20;

struct Past {
    id: &'static str,
    gebiet: &'static str,
    /// How long ago it began.
    ago: u64,
    minutes: u64,
    persons: u16,
    /// Its part of what is done there, in percent (at most what the ones before it left).
    share: usize,
    /// Minutes somebody added afterwards, by guess.
    guessed: u64,
}

const PAST: [Past; 6] = [
    Past { id: "nord-1", gebiet: "nordstadt", ago: 9 * DAY + 3 * 60 * MIN, minutes: 95, persons: 3, share: 25, guessed: 0 },
    Past { id: "nord-2", gebiet: "nordstadt", ago: 6 * DAY + 5 * 60 * MIN, minutes: 130, persons: 4, share: 30, guessed: 0 },
    Past { id: "nord-3", gebiet: "nordstadt", ago: 3 * DAY + 2 * 60 * MIN, minutes: 40, persons: 2, share: 20, guessed: 60 },
    Past { id: "sued-1", gebiet: "suedviertel", ago: 7 * DAY + 4 * 60 * MIN, minutes: 150, persons: 5, share: 45, guessed: 0 },
    Past { id: "sued-2", gebiet: "suedviertel", ago: 2 * DAY + 6 * 60 * MIN, minutes: 110, persons: 3, share: 100, guessed: 0 },
    Past { id: "hang-1", gebiet: "am-hang", ago: DAY + 4 * 60 * MIN, minutes: 50, persons: 2, share: 100, guessed: 0 },
];

/// The past Läufe of a Gebiet: each takes its houses out of what is done there.
pub(crate) fn go_out(local: &mut Local, done: &mut Done, now: u64) {
    let blatt = BlattId::own(&GebietId::new(done.plan.id));
    let all = done.houses.len();
    let workers = workers_of(done.plan);
    let Some(lead) = workers.last() else { return };
    for past in PAST.iter().filter(|p| p.gebiet == done.plan.id) {
        let (began, id) = (now - past.ago, LaufId::new(past.id));
        let run = LaufIn { id: id.clone(), blatt: blatt.clone(), persons: past.persons, join: Join::Team, sonder: false, at: None };
        put(local, lead, Body::RunStart { run }, began);
        let houses: Vec<_> = done.houses.drain(..(all * past.share / 100).min(done.houses.len())).collect();
        let step = past.minutes * MIN / (houses.len() as u64 + 1);
        // each brings every so many houses, as a phone does
        for (i, chunk) in houses.chunks(CHUNK).enumerate() {
            let worker = workers[i % workers.len()];
            let at = |n: usize| began + step * (i * CHUNK + n + 1) as u64;
            let mark = |(n, (_, key, status)): (usize, &(usize, _, _))| MarkIn {
                key: Clone::clone(key),
                status: *status,
                op: stamp(worker, at(n), 0),
                lauf: Some(id.clone()),
                nachtrag: false,
            };
            put(local, worker, Body::Marks { blatt: blatt.clone(), marks: chunk.iter().enumerate().map(mark).collect() }, at(chunk.len() - 1));
        }
        let ended = began + past.minutes * MIN;
        put(local, lead, Body::RunEnd { id: id.clone(), at: None }, ended);
        if past.guessed > 0 {
            put(local, lead, Body::RunEstimate { id, ran: past.guessed * MIN }, ended);
        }
    }
}

/// Ost 2 was collected in by Jo, who marked nothing and forgot to end the Lauf; three days later Kim said that all of it is done.
pub(crate) fn collect(local: &mut Local, now: u64) {
    let blatt = BlattId::own(&GebietId::new("ost-2"));
    let began = now - 5 * DAY;
    let run = CollectIn { gebiet: GebietId::new("ost-2"), lauf: LaufId::new("sammeln-ost-2"), persons: 2, at: None };
    put(local, "p-jo", Body::Collect(run), began);
    put(local, "p-kim", Body::Fertig(FertigIn { blatt, fertig: true, at: None, geschaetzt: 0 }), began + 3 * DAY);
}
