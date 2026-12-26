//! The random source, and what the people of the small Aktion might send next.
use crate::*;
use fm_domain::{note::Flag, Counts, Lauf, NoteId, NoteIn, RahmenIn, Sheet, Stand, World};
use fm_rights::Capability;

/// xorshift64*: small, fixed, good enough to shuffle and to choose.
pub struct Rng(pub u64);

impl Rng {
    pub fn draw(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.draw() % n as u64) as usize
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

const AUSTEILEN: [&str; 4] = ["a1", "a2", "a3", "a4"];
const SUBS: [&str; 3] = ["h1", "h2", "h3"];
const GRUPPEN: [&str; 3] = ["nord", "sued", "ost"];

/// Ids are never used again, so a place whose Gebiet (or Gruppe) was deleted gets the next id: `a1`, `a1.1`, `a1.2`, …
fn current(taken: impl Fn(&str) -> bool, place: &str) -> String {
    (0..).map(|n| if n == 0 { place.to_string() } else { format!("{place}.{n}") }).find(|id| !taken(id)).unwrap_or_default()
}
fn place(world: &World, place: &str) -> String {
    current(|id| world.gebiete.get(&gebiet(id)).is_some_and(|h| h.deleted), place)
}
fn team(world: &World, name: &str) -> String {
    current(|id| world.gruppen.get(&gruppe(id)).is_some_and(|h| h.deleted), name)
}
fn any_gebiet(rng: &mut Rng, world: &World) -> String {
    place(world, rng.pick(&["a1", "a2", "a3", "a4", "h", "h1", "h2", "h3"]))
}
/// A sheet: mostly that of the task the Gebiet was drawn for, sometimes the one for collecting (which not every Gebiet has).
fn any_blatt(rng: &mut Rng, world: &World) -> String {
    let id = any_gebiet(rng, world);
    if rng.chance(25) {
        format!("{id}!e")
    } else {
        id
    }
}
/// A Lauf that is there (mostly), or the id the next one gets.
fn any_lauf(rng: &mut Rng, world: &World, fresh: bool) -> LaufId {
    let n = world.laeufe.len() + world.laeufe_weg.len();
    LaufId::new(format!("l{}", if fresh || n == 0 { n } else { rng.below(n) }))
}

/// Something about a Lauf that is there: its people, a pause, its end, going on, its clock put right.
fn run_change(rng: &mut Rng, world: &World, wall: u64) -> Body {
    let (id, at) = (any_lauf(rng, world, false), rng.chance(70).then_some(wall));
    match rng.below(11) {
        0..=2 => Body::RunUpdate { id, persons: Some(rng.below(9) as u16), join: None, paused: None, at },
        3 => Body::RunUpdate { id, persons: None, join: None, paused: Some(rng.chance(50)), at },
        4..=6 => Body::RunEnd { id, at },
        7..=8 => Body::RunResume { id, at },
        9 => Body::RunEstimate { id, ran: rng.below(4) as u64 * 900_000 },
        _ => {
            let lauf = world.laeufe.get(&id);
            let mut uhr = lauf.map(|l| l.changes()).unwrap_or_default();
            let seen = if rng.chance(90) { uhr.clone() } else { Vec::new() };
            uhr.iter_mut().take(1).for_each(|c| c.at -= rng.below(5_000) as u64);
            Body::RunCorrect { id, seen, uhr, ended_at: lauf.and_then(|l| l.ended_at) }
        }
    }
}

/// What a lead does with a Lauf as a whole, mostly with one that is over, and rather deletes one that is taken back.
fn run_care(rng: &mut Rng, world: &World) -> Body {
    let mut over: Vec<&Lauf> = world.laeufe.values().filter(|l| l.ended_at.is_some()).collect();
    if over.is_empty() || rng.chance(10) {
        over = world.laeufe.values().collect();
    }
    let Some(lauf) = (!over.is_empty()).then(|| *rng.pick(&over)) else { return Body::RunEnd { id: any_lauf(rng, world, false), at: None } };
    let id = lauf.id.clone();
    match rng.below(10) {
        0 => Body::RunRename { id, name: rng.chance(80).then(|| format!("Lauf {}", rng.below(3))) },
        1..=5 if lauf.zurueck.is_some() || rng.chance(15) => {
            Body::RunRemove { id, gilt: rng.chance(40), ended_at: lauf.ended_at.map(|at| at + u64::from(rng.chance(10))) }
        }
        _ => Body::RunWithdraw { id, gilt: lauf.zurueck.is_some() },
    }
}

/// The revision a device would send: mostly the one that is current, sometimes one that is not.
fn base_rev(rng: &mut Rng, current: Option<u64>) -> u64 {
    match current {
        Some(rev) if rng.chance(85) => rev,
        Some(rev) => rev.saturating_sub(1),
        None => 0,
    }
}

/// Given to a Gruppe for collecting, now and then.
fn sometimes_collected(rng: &mut Rng, world: &World, body: Body) -> Body {
    if rng.chance(40) {
        collected_by(body, &team(world, rng.pick(&GRUPPEN)))
    } else {
        body
    }
}

fn gebiet_body(rng: &mut Rng, world: &World) -> Body {
    let rev_of = |id: &str| world.gebiete.get(&gebiet(id)).map(|h| h.value.rev);
    if rng.chance(55) {
        let i = rng.below(4);
        let id = place(world, AUSTEILEN[i]);
        // sometimes drawn over the neighbour's place
        let ring = square(if rng.chance(12) { (i as u32 + 1) % 4 } else { i as u32 }, 0);
        let gruppe = rng.chance(85).then(|| team(world, rng.pick(&GRUPPEN)));
        let body = area(&id, Art::Austeilen, gruppe.as_deref(), None, ring, base_rev(rng, rev_of(&id)));
        sometimes_collected(rng, world, body)
    } else if rng.chance(25) {
        let id = place(world, "h");
        let body = area(&id, Art::Abholen, None, None, square(0, 2), base_rev(rng, rev_of(&id)));
        sometimes_collected(rng, world, body)
    } else {
        let i = rng.below(3);
        let id = place(world, SUBS[i]);
        let ring = if rng.chance(10) { inner(1, 2, 0) } else { inner(0, 2, if rng.chance(12) { (i as u32 + 1) % 3 } else { i as u32 }) };
        let body = area(&id, Art::Abholen, None, Some(&place(world, "h")), ring, base_rev(rng, rev_of(&id)));
        sometimes_collected(rng, world, body)
    }
}

/// What the people of the small Aktion might send next, sensible or not. `counts` says how many live marks and notes a Gebiet holds in all
/// tasks on some keys (on all, for `None`): what a device shows before a clean-up, and so what it sends as agreed.
pub fn random_body(rng: &mut Rng, world: &World, now: u64, who: &Caller, counts: &dyn Fn(&str, Option<&[Key]>) -> Counts) -> Body {
    let wall = |rng: &mut Rng| now + rng.below(6_000) as u64 - 3_000;
    match rng.below(100) {
        0..=33 => {
            let lauf = rng.chance(60).then(|| any_lauf(rng, world, false));
            let one = |rng: &mut Rng| MarkIn { lauf: lauf.clone(), ..mark(house(rng.below(9)), *rng.pick(&Status::ALL), stamp(wall(rng), &who.principal)) };
            let batch = (0..1 + rng.below(4)).map(|_| one(rng)).collect();
            marks(&any_blatt(rng, world), batch)
        }
        34..=39 => run_care(rng, world),
        40..=47 => {
            let g = any_blatt(rng, world);
            let n = rng.below(5);
            // notes n3 and n4 are Sondermarker (by their id, so that an edit of one stays one; no draw of its own keeps the runs as they were)
            let pin = (n >= 3).then(|| fm_domain::note::Pin {
                art: Default::default(),
                title: "Kiste".into(),
                punkt: None,
                status: fm_domain::note::PinStatus::ALL[n % 2],
            });
            let note = NoteIn {
                id: NoteId::new(format!("n{n}")),
                key: house(rng.below(3)),
                blatt: blatt(&g),
                flag: rng.chance(50).then_some(Flag::Info),
                text: if rng.chance(80) { "Hinweis".into() } else { String::new() },
                rev: stamp(wall(rng), &who.principal),
                deleted: rng.chance(15),
                pin,
            };
            Body::Note { note }
        }
        48 => {
            // mostly running, so that the others have something to do
            let mut stand = || if rng.chance(75) { Stand::Laeuft } else { *rng.pick(&[Stand::Aus, Stand::Geplant, Stand::Abgeschlossen]) };
            let (verteilen, einsammeln) = (stand(), stand());
            let base_rev = base_rev(rng, Some(world.rahmen.rev));
            Body::Rahmen { rahmen: RahmenIn { von: Some(1), bis: Some(rng.below(9) as u64), verteilen, einsammeln, base_rev } }
        }
        49..=52 => {
            let id = team(world, rng.pick(&GRUPPEN));
            let rev = base_rev(rng, world.gruppen.get(&gruppe(&id)).map(|h| h.value.rev));
            Body::Gruppe {
                gruppe: GruppeIn {
                    id: gruppe(&id),
                    name: format!("{id} {}", rng.below(3)),
                    color: rng.below(32) as u8,
                    size: Some(rng.below(9) as u16),
                    schalter: rng.chance(60).then(|| (0..rng.below(3)).map(|_| (*rng.pick(&Capability::OF_A_TEAM), rng.chance(50))).collect()),
                    base_rev: rev,
                },
            }
        }
        53..=54 => {
            let id = team(world, rng.pick(&GRUPPEN));
            Body::GruppeRemove { id: gruppe(&id), base_rev: base_rev(rng, world.gruppen.get(&gruppe(&id)).map(|h| h.value.rev)) }
        }
        55..=66 => gebiet_body(rng, world),
        67..=69 => {
            let id = any_gebiet(rng, world);
            Body::GebietRemove { id: gebiet(&id), base_rev: base_rev(rng, world.gebiete.get(&gebiet(&id)).map(|h| h.value.rev)) }
        }
        70..=74 => {
            let (id, g) = (any_lauf(rng, world, true), any_gebiet(rng, world));
            Body::Collect(CollectIn { gebiet: gebiet(&g), lauf: id, persons: rng.below(4) as u16, at: rng.chance(30).then(|| wall(rng)) })
        }
        75..=76 => Body::Release { gebiet: gebiet(&any_gebiet(rng, world)), at: rng.chance(30).then(|| wall(rng)) },
        77..=78 => {
            let (blatt, fertig) = (blatt(&any_blatt(rng, world)), rng.chance(50));
            Body::Fertig(FertigIn { blatt, fertig, at: rng.chance(30).then(|| wall(rng)), geschaetzt: 0 })
        }
        79..=83 => Body::RunStart {
            run: LaufIn {
                id: any_lauf(rng, world, true),
                blatt: blatt(&any_blatt(rng, world)),
                persons: rng.below(9) as u16,
                join: *rng.pick(&[Join::Team, Join::Privat, Join::Alle]),
                at: rng.chance(50).then(|| wall(rng)),
            },
        },
        84..=89 => {
            let at = wall(rng);
            run_change(rng, world, at)
        }
        90..=95 => {
            // also the orphans of a Gebiet that was deleted
            let g = if rng.chance(30) { rng.pick(&["a1", "a2", "h1"]).to_string() } else { any_gebiet(rng, world) };
            let keys: Option<Vec<Key>> = rng.chance(70).then(|| (0..1 + rng.below(3)).map(|_| house(rng.below(9))).collect());
            let mut expect = counts(&g, keys.as_deref());
            expect.marks += u32::from(rng.chance(10));
            Body::Cleanup { gebiet: gebiet(&g), keys, expect }
        }
        _ => Body::Move {
            from: gebiet(&any_gebiet(rng, world)),
            to: gebiet(&any_gebiet(rng, world)),
            keys: (0..1 + rng.below(4)).map(|_| house(rng.below(9))).collect(),
        },
    }
}

/// How much a Gebiet holds in all its tasks, on some keys or on all: what [`random_body`] asks.
pub fn held_in(sheet: impl Fn(&BlattId) -> Option<Sheet>, g: &str, keys: Option<&[Key]>) -> Counts {
    let on = |key: &Key| keys.is_none_or(|k| k.contains(key));
    let held = [blatt(g), blatt(&format!("{g}!e"))].into_iter().filter_map(|b| sheet(&b));
    held.fold(Counts::default(), |sum, s| {
        sum + Counts {
            marks: s.live_marks().filter(|(k, _)| on(k)).count() as u32,
            notes: s.notes.values().filter(|n| !n.deleted && on(&n.key)).count() as u32,
        }
    })
}

/// The people who send in a random run: more of those who may do something.
pub fn crowd() -> Vec<Caller> {
    vec![admin(), admin(), admin(), lead(), anna(), anna(), ben(), helper("hugo"), helper("heidi"), viewer(), stranger()]
}
