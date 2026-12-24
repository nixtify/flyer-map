//! What is distributed is marked in a Lauf; the device knows it before it asks, also without a network.
mod rig;

use fm_domain::{Body, Join, LaufId, LaufIn, LaufStatus, Reason, Status};
use fm_testkit::*;
use rig::{Rig, PACE};

fn run(id: &str, g: &str, sonder: bool) -> Body {
    Body::RunStart { run: LaufIn { id: LaufId::new(id), blatt: blatt(g), persons: 1, join: Join::Team, sonder, at: None } }
}
fn try_mark(rig: &mut Rig, g: &str, n: usize) -> Result<(), Reason> {
    rig.device.mark(&blatt(g), &[house(n)], Status::Completed, rig.now).map(|dos| rig.run(dos))
}
fn marks_in(rig: &Rig, g: &str) -> bool {
    rig.device.marks_in(&blatt(g), rig.now)
}

#[test]
fn distributing_takes_a_lauf_of_this_gebiet_and_collecting_takes_none() {
    let mut rig = Rig::live(admin());
    for g in ["a1", "a2", "a1!e"] {
        rig.open(g);
    }
    assert_eq!((marks_in(&rig, "a1"), try_mark(&mut rig, "a1", 1)), (false, Err(Reason::OhneLauf)));
    assert_eq!((rig.device.waiting(), rig.status("a1", 1)), (0, Status::Open), "nothing is shown that will not hold");
    assert_eq!((marks_in(&rig, "a1!e"), try_mark(&mut rig, "a1!e", 1)), (true, Ok(())));
    let dos = rig.device.join(Some(LaufId::new("da-a1")));
    rig.run(dos);
    assert_eq!((marks_in(&rig, "a1"), try_mark(&mut rig, "a1", 1)), (true, Ok(())));
    assert_eq!((marks_in(&rig, "a2"), try_mark(&mut rig, "a2", 1)), (false, Err(Reason::OhneLauf)), "out next door is not out here");
    // it ends elsewhere: the device says no from then on
    rig.other(&admin(), Body::RunEnd { id: LaufId::new("da-a1"), at: None });
    rig.beat();
    assert_eq!((marks_in(&rig, "a1"), try_mark(&mut rig, "a1", 2)), (false, Err(Reason::OhneLauf)));
}

/// Two phones of one Gruppe without a network both begin in the same Gebiet, and one of them is told of the end of its Lauf too late: nothing is lost.
#[test]
fn what_was_marked_without_a_network_arrives_with_its_lauf() {
    let mut rig = Rig::live(lead());
    rig.open("a1");
    rig.drop_connection();
    rig.other(&anna(), run("hers", "a1", false));
    for (g, id, sonder, n) in [("a1", "mine", false, 1), ("a1", "right", true, 2)] {
        let (_, dos) = rig.device.act(run(id, g, sonder), rig.now);
        rig.run(dos);
        let dos = rig.device.join(Some(LaufId::new(id)));
        rig.run(dos);
        try_mark(&mut rig, g, n).expect("in what was just begun");
        if sonder {
            let (_, dos) = rig.device.act(Body::RunEnd { id: LaufId::new(id), at: None }, rig.now);
            rig.run(dos);
        }
    }
    for _ in 0..8 {
        rig.tick(PACE);
        rig.beat();
        rig.bring();
    }
    assert_eq!((rig.stored("a1", 1), rig.stored("a1", 2), rig.device.waiting()), (Some(Status::Completed), Some(Status::Completed), 0));
    let world = rig.server.world();
    let it = |id: &str| world.laeufe.get(&LaufId::new(id)).map(|l| (l.sonder, l.houses, l.status)).unwrap();
    assert_eq!(it("mine"), (false, 1, LaufStatus::Active));
    assert_eq!(it("right"), (true, 1, LaufStatus::Ended));
    assert_eq!(it("hers"), (false, 0, LaufStatus::Active), "and the one of the others goes on beside it");
}
