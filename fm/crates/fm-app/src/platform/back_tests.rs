use super::{Steps, Todo::*};

#[test]
fn a_step_back_closes_one_thing() {
    let mut s = Steps::default();
    assert_eq!(s.turned(1), Push(1, 1));
    assert_eq!(s.turned(2), Push(2, 2));
    assert_eq!(s.popped(1), Close(1));
    assert_eq!(s.turned(1), Nothing, "the step is used up");
    assert_eq!(s.popped(0), Close(1));
    assert_eq!(s.turned(0), Nothing, "the next one is the browser's");
}

#[test]
fn closed_in_the_app_their_steps_go_too() {
    let mut s = Steps::default();
    s.turned(3);
    assert_eq!(s.turned(0), Go(-3));
    assert_eq!(s.popped(0), Nothing);
    assert_eq!(s, Steps::default());
}

#[test]
fn opened_again_before_the_steps_are_gone() {
    let mut s = Steps::default();
    s.turned(2);
    s.turned(0);
    assert_eq!(s.turned(1), Nothing, "not yet: the steps on their way out would take the new one along");
    assert_eq!(s.popped(0), Push(1, 1));
    assert_eq!(s.popped(0), Close(1));
}

#[test]
fn several_steps_at_once() {
    let mut s = Steps::default();
    s.turned(3);
    assert_eq!(s.popped(1), Close(2));
    assert_eq!(s.turned(1), Nothing);
}

#[test]
fn what_could_not_close_gets_its_step_again() {
    let mut s = Steps::default();
    s.turned(1);
    assert_eq!(s.popped(0), Close(1));
    assert_eq!(s.turned(1), Push(1, 1));
}

#[test]
fn forward_leads_nowhere() {
    let mut s = Steps::default();
    s.turned(1);
    s.popped(0);
    assert_eq!(s.popped(1), Go(-1));
    assert_eq!(s.popped(0), Nothing);
}

#[test]
fn a_reload_leaves_the_steps_of_before() {
    let mut s = Steps { at: 2, ..Steps::default() };
    assert_eq!(s.settle(), Go(-2));
    assert_eq!(s.turned(1), Nothing, "not yet");
    assert_eq!(s.popped(0), Push(1, 1));
}

#[test]
fn a_link_followed_closes_nothing_and_leaves_no_step() {
    let mut s = Steps::default();
    s.turned(2);
    assert_eq!(s.followed(), Go(-1));
    assert_eq!(s.popped(2), Nothing);
    assert_eq!(s.popped(1), Close(1), "the way back is as it was");
    s.turned(0);
    assert_eq!(s.followed(), Nothing, "while the steps of before are on their way out");
    assert_eq!(s.popped(1), Go(-1));
}
