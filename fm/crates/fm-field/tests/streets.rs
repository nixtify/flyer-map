//! How long the streets of a field are.
use fm_domain::Key;
use fm_field::{Field, Street};

#[test]
fn the_streets_are_measured_along_their_bends_and_paths_are_none() {
    // a hundredth of a degree to the north is 1 105.74 m, one to the east at 60° half of 1 113.2 m
    let street = |key: &str, line: Vec<[f64; 2]>, path| Street { key: Key::segment(key), name: String::new(), line, path };
    let bent = street("a", vec![[9.0, 60.0], [9.01, 60.0], [9.01, 60.01]], false);
    let field = Field { streets: vec![bent, street("b", vec![[9.0, 60.0], [9.0, 60.01]], true), street("c", Vec::new(), false)], houses: Vec::new() };
    assert!((1_661..=1_663).contains(&field.streets_m()), "{}", field.streets_m());
    let pinned = field.pinned(Vec::new(), "t".into());
    assert_eq!((pinned.houses, pinned.streets_m), (0, Some(field.streets_m())));
}
