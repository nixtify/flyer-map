//! What real places have and the made-up one has not: several addresses in one building, and buildings drawn as relations.
use fm_domain::map::CellId;
use fm_field::Address;
use fm_maps::{derive, Piece, PieceHouse};
use serde_json::{json, Value};

const CELL: CellId = CellId { x: 433, y: 2560 };
/// One step is about 7 m by 11 m.
fn at(x: f64, y: f64) -> Value {
    json!({ "lon": 13.005 + x * 0.0001, "lat": 51.205 + y * 0.0001 })
}
fn line(points: &[(f64, f64)]) -> Vec<Value> {
    points.iter().map(|p| at(p.0, p.1)).collect()
}
fn road() -> Value {
    json!({"type": "way", "id": 1, "nodes": [11, 12], "tags": {"highway": "residential", "name": "Marktstraße"}, "geometry": line(&[(-5.0, 0.0), (20.0, 0.0)])})
}
fn building(id: i64, x: f64, tags: Value) -> Value {
    json!({"type": "way", "id": id, "tags": tags, "geometry": line(&[(x, 1.0), (x + 3.0, 1.0), (x + 3.0, 3.0), (x, 3.0), (x, 1.0)])})
}
fn entrance(id: i64, x: f64, street: Option<&str>, number: &str) -> Value {
    let mut node = at(x, 2.0);
    node["type"] = "node".into();
    node["id"] = id.into();
    node["tags"] = json!({ "addr:housenumber": number });
    if let Some(s) = street {
        node["tags"]["addr:street"] = s.into();
    }
    node
}
fn piece(elements: Vec<Value>) -> Piece {
    derive(&json!({ "elements": elements }), CELL).unwrap()
}
fn house<'a>(piece: &'a Piece, key: &str) -> &'a PieceHouse {
    piece.houses.iter().find(|h| h.key.as_str() == key).unwrap_or_else(|| panic!("{key} is missing: {:?}", piece.houses))
}
fn more(street: Option<&str>, number: &str) -> Address {
    Address { street: street.map(String::from), number: number.into() }
}

#[test]
fn a_building_keeps_every_address_inside_it_once_and_stays_one_house() {
    let piece = piece(vec![
        road(),
        building(5, 0.0, json!({"building": "yes", "addr:street": "Marktstraße", "addr:housenumber": "5;7"})),
        entrance(101, 2.5, Some("Am Wall"), "2"),
        entrance(102, 0.5, Some("Marktstraße"), "7"),
        entrance(103, 1.0, None, "5a"),
        entrance(104, 1.5, Some("Marktstraße"), "5a"),
        entrance(105, 9.0, Some("Marktstraße"), "11"),
    ]);
    let h = house(&piece, "h:h5");
    assert_eq!(h.number, "5;7");
    assert_eq!(h.more, vec![more(None, "5a"), more(Some("Am Wall"), "2")], "5 and 7 are said already, 5a is there once, 11 stands outside");
    assert_eq!(piece.houses.len(), 2, "and 11 is a house of its own");
}

#[test]
fn of_several_entrances_one_is_the_address_and_the_others_are_kept() {
    let piece = piece(vec![
        road(),
        building(5, 0.0, json!({"building": "apartments"})),
        entrance(101, 0.3, Some("Marktstraße"), "1"),
        entrance(102, 1.4, Some("Marktstraße"), "3"),
        entrance(103, 2.8, Some("Marktstraße"), "5"),
    ]);
    let h = house(&piece, "h:h5");
    assert_eq!((h.number.as_str(), h.more.clone()), ("3", vec![more(None, "1"), more(None, "5")]), "the one nearest the middle comes first");
    assert_eq!(piece.houses.len(), 1);
}

#[test]
fn an_address_in_the_corner_a_building_leaves_free_is_not_inside_it() {
    let corner = json!({"type": "way", "id": 5, "tags": {"building": "yes", "addr:street": "Marktstraße", "addr:housenumber": "5"},
        "geometry": line(&[(0.0, 1.0), (6.0, 1.0), (6.0, 2.0), (0.0, 6.0), (0.0, 1.0)])});
    let piece = piece(vec![
        road(),
        corner,
        entrance(101, 1.0, None, "5a"),
        json!({"type": "node", "id": 102, "lon": at(5.5, 5.5)["lon"], "lat": at(5.5, 5.5)["lat"], "tags": {"addr:housenumber": "7", "addr:street": "Marktstraße"}}),
    ]);
    assert_eq!(house(&piece, "h:h5").more, vec![more(None, "5a")]);
    assert_eq!(piece.houses.len(), 2);
}

fn relation(ways: Vec<Value>) -> Value {
    json!({"type": "relation", "id": 5, "tags": {"type": "multipolygon", "building": "apartments", "addr:street": "Marktstraße", "addr:housenumber": "9"}, "members": ways})
}

#[test]
fn a_building_drawn_as_a_relation_is_a_house_with_a_key_of_its_own() {
    let piece = piece(vec![
        road(),
        // the same number as the relation: ways and relations count on their own
        building(5, 10.0, json!({"building": "house", "addr:housenumber": "1"})),
        relation(vec![
            json!({"type": "way", "ref": 71, "role": "outer", "geometry": line(&[(0.0, 1.0), (4.0, 1.0), (4.0, 4.0)])}),
            json!({"type": "way", "ref": 72, "role": "outer", "geometry": line(&[(0.0, 1.0), (0.0, 4.0), (4.0, 4.0)])}),
            json!({"type": "way", "ref": 73, "role": "inner", "geometry": line(&[(1.0, 2.0), (3.0, 2.0), (3.0, 3.0), (1.0, 2.0)])}),
        ]),
        // a house in the courtyard is the hole of the relation and stays a house of its own
        json!({"type": "way", "id": 73, "tags": {"building": "house"}, "geometry": line(&[(1.0, 2.0), (3.0, 2.0), (3.0, 3.0), (1.0, 2.0)])}),
    ]);
    house(&piece, "h:h73");
    let h = house(&piece, "h:r5");
    assert_eq!((h.number.as_str(), h.ring.len()), ("9", 5));
    assert!(h.key.is_wire_valid() && h.street.is_some());
    assert_eq!(house(&piece, "h:h5").number, "1");
}

#[test]
fn a_relation_around_a_building_that_is_there_already_is_not_a_second_house() {
    let outer = line(&[(0.0, 1.0), (3.0, 1.0), (3.0, 3.0), (0.0, 3.0), (0.0, 1.0)]);
    let piece = piece(vec![
        road(),
        relation(vec![json!({"type": "way", "ref": 6, "role": "outer", "geometry": outer})]),
        building(6, 0.0, json!({"building": "house", "addr:housenumber": "9"})),
    ]);
    assert_eq!(piece.houses.iter().map(|h| h.key.as_str()).collect::<Vec<_>>(), vec!["h:h6"]);
}

/// A block 210 m by 220 m with a courtyard, drawn as a relation.
fn block(mut tags: Value) -> Value {
    tags["type"] = "multipolygon".into();
    json!({"type": "relation", "id": 5, "tags": tags, "members": [
        {"type": "way", "ref": 71, "role": "outer", "geometry": line(&[(0.0, 1.0), (30.0, 1.0), (30.0, 21.0), (0.0, 21.0), (0.0, 1.0)])},
        {"type": "way", "ref": 72, "role": "inner", "geometry": line(&[(3.0, 4.0), (27.0, 4.0), (27.0, 18.0), (3.0, 18.0), (3.0, 4.0)])},
    ]})
}
fn point(id: i64, x: f64, y: f64, number: &str) -> Value {
    let mut node = entrance(id, x, Some("Marktstraße"), number);
    node["lat"] = at(x, y)["lat"].clone();
    node
}
fn keys(piece: &Piece) -> Vec<&str> {
    piece.houses.iter().map(|h| h.key.as_str()).collect()
}

#[test]
fn a_large_block_takes_its_address_from_its_entrances_however_far_they_are_from_its_middle() {
    let piece = piece(vec![road(), block(json!({"building": "yes"})), point(101, 14.0, 1.5, "1"), point(102, 29.0, 2.0, "3")]);
    assert_eq!(keys(&piece), vec!["h:r5"]);
    let h = house(&piece, "h:r5");
    assert_eq!((h.number.as_str(), h.addr.as_deref(), h.more.clone()), ("1", Some("Marktstraße"), vec![more(None, "3")]));
    assert_eq!(h.holes.len(), 1);
    let entrance = [13.0064, 51.20515];
    assert!((0..2).all(|i| (h.at[i] - entrance[i]).abs() < 1e-7), "it stands where one goes in, not in the courtyard: {:?}", h.at);
    assert!(h.street.is_some(), "so the street in front of it is near enough");
}

#[test]
fn a_block_without_an_address_stands_at_a_corner_of_itself() {
    let piece = piece(vec![road(), block(json!({"building": "apartments"}))]);
    let h = house(&piece, "h:r5");
    assert!(h.ring.contains(&h.at) || h.holes[0].contains(&h.at), "{:?}", h.at);
}

#[test]
fn what_stands_in_the_courtyard_keeps_its_address_and_the_block_does_not_take_it() {
    // the courtyard's address lies at the very middle of the block
    let court = || point(102, 15.0, 11.0, "9a");
    let inhabited = piece(vec![road(), block(json!({"building": "yes"})), point(101, 14.0, 1.5, "9"), court()]);
    let h = house(&inhabited, "h:r5");
    assert_eq!((h.number.as_str(), h.more.len()), ("9", 0));
    assert_eq!(house(&inhabited, "h:a102").number, "9a");
    let without = piece(vec![road(), block(json!({"building": "yes"})), court()]);
    assert_eq!(keys(&without), vec!["h:a102"], "nor when it has none of its own");
}

#[test]
fn a_number_without_a_street_takes_the_street_from_its_own_entrance() {
    let piece = piece(vec![road(), building(5, 0.0, json!({"building": "house", "addr:housenumber": "5"})), entrance(101, 1.0, Some("Marktstraße"), "5")]);
    let h = house(&piece, "h:h5");
    assert_eq!((h.addr.as_deref(), h.more.len()), (Some("Marktstraße"), 0));
}

#[test]
fn a_way_that_is_the_whole_outline_takes_the_address_and_the_courtyard_of_its_relation() {
    let mut way = block(json!({}))["members"][0].clone();
    (way["id"], way["tags"]) = (71.into(), json!({"building": "yes"}));
    let piece = piece(vec![road(), way, block(json!({"building": "yes", "addr:street": "Marktstraße", "addr:housenumber": "9"}))]);
    assert_eq!(keys(&piece), vec!["h:h71"]);
    assert_eq!((house(&piece, "h:h71").number.as_str(), house(&piece, "h:h71").holes.len()), ("9", 1));
}

#[test]
fn a_piece_from_before_further_addresses_and_courtyards_is_still_read() {
    let old = br#"{"v":1,"cell":{"x":433,"y":2560},"engine":"engine-v5.6/maps-1","streets":[],"houses":[{"key":"h:h5","at":[13.005,51.205],"ring":[],"number":"5"}]}"#;
    let piece = Piece::read(old, &fm_maps::name_of(old)).unwrap();
    let h = house(&piece, "h:h5");
    assert_eq!((h.number.as_str(), h.more.len(), h.holes.len()), ("5", 0, 0));
}

/// The bytes the app wrote until December 2026 (made with that build). Nothing writes them any more, but Gebiete have them pinned for good.
#[test]
fn a_piece_of_the_old_format_is_read_with_everything_in_it() {
    let bytes = include_bytes!("data/format-1.json");
    let old: Value = serde_json::from_slice(bytes).unwrap();
    let piece = Piece::read(bytes, "0ac42fbd0d1cbbdc0351a95490b882d22d70a4279931eb2d4025ec6ce20a88f7").unwrap();
    let or = |v: &Value, other: Value| if v.is_null() { other } else { v.clone() };
    let streets: Vec<Value> = piece.streets.iter().map(|s| json!([s.key.as_str(), s.name, s.line, s.path])).collect();
    let houses: Vec<Value> = piece
        .houses
        .iter()
        .map(|h| {
            let more: Vec<Value> = h.more.iter().map(|a| json!([a.street, a.number])).collect();
            json!([h.key.as_str(), h.at, h.ring, h.holes, h.street.as_ref().map(|s| s.as_str()), h.number, h.addr, more])
        })
        .collect();
    let said = |list: &str, of: &dyn Fn(&Value) -> Value| old[list].as_array().unwrap().iter().map(of).collect::<Vec<_>>();
    assert_eq!(streets, said("streets", &|s| json!([s["key"], s["name"], s["line"], or(&s["path"], json!(false))])));
    let more = |h: &Value| h["more"].as_array().into_iter().flatten().map(|a| json!([a["street"], a["number"]])).collect::<Vec<_>>();
    let house = |h: &Value| json!([h["key"], h["at"], h["ring"], or(&h["holes"], json!([])), h["street"], or(&h["number"], json!("")), h["addr"], more(h)]);
    assert_eq!(houses, said("houses", &house));
    assert!(piece.streets.iter().any(|s| s.path) && piece.houses.iter().any(|h| !h.holes.is_empty()) && piece.houses.iter().any(|h| h.more.len() == 2));
}

#[test]
fn a_way_keeps_its_own_street_when_its_relation_has_no_address() {
    let mut way = block(json!({}))["members"][0].clone();
    (way["id"], way["tags"]) = (71.into(), json!({"building": "house", "addr:street": "Am Wall"}));
    let piece = piece(vec![road(), way, block(json!({"building": "yes"}))]);
    assert_eq!(house(&piece, "h:h71").addr.as_deref(), Some("Am Wall"));
}

#[test]
fn an_address_written_out_names_the_own_street_first_and_counts_its_numbers() {
    let entrances = [(101, 0.5, "10"), (102, 1.0, "7"), (103, 2.0, "5a")].map(|(id, x, n)| entrance(id, x, Some("Marktstraße"), n));
    let mut elements = vec![road(), building(5, 0.0, json!({"building": "yes", "addr:street": "Marktstraße", "addr:housenumber": "5"}))];
    elements.extend(entrances);
    elements.push(entrance(104, 2.5, Some("Am Wall"), "2"));
    let square = [[13.0, 51.2], [13.02, 51.2], [13.02, 51.21], [13.0, 51.21], [13.0, 51.2]];
    let field = fm_maps::assemble(&[piece(elements)], &square);
    assert_eq!(field.address(&field.houses[0]), "Marktstraße 5, 5a, 7, 10, …");
}

#[test]
fn a_way_that_is_only_some_building_becomes_what_its_relation_says_it_is() {
    let mut way = block(json!({}))["members"][0].clone();
    (way["id"], way["tags"]) = (71.into(), json!({"building": "yes"}));
    assert_eq!(keys(&piece(vec![road(), way, block(json!({"building": "apartments"}))])), vec!["h:h71"]);
}

#[test]
fn a_part_of_a_relation_that_is_a_building_itself_does_not_stand_for_the_whole() {
    let ring = line(&[(32.0, 1.0), (34.0, 1.0), (34.0, 3.0), (32.0, 1.0)]);
    let garage = json!({"type": "way", "id": 74, "tags": {"building": "garage"}, "geometry": ring});
    let mut whole = block(json!({"building": "apartments", "addr:housenumber": "9"}));
    whole["members"].as_array_mut().unwrap().push(json!({"type": "way", "ref": 74, "role": "outer", "geometry": ring}));
    assert_eq!(keys(&piece(vec![road(), garage, whole])), vec!["h:r5"]);
}

#[test]
fn a_relation_that_only_gathers_the_parts_of_a_building_is_no_second_house() {
    let mut parts = block(json!({"building": "apartments", "addr:housenumber": "9"}));
    (parts["id"], parts["tags"]["type"]) = (6.into(), "building".into());
    assert_eq!(keys(&piece(vec![road(), block(json!({"building": "apartments"})), parts])), vec!["h:r5"]);
}

#[test]
fn a_path_no_house_stands_on_is_not_in_the_piece() {
    let path = json!({"type": "way", "id": 2, "nodes": [21, 22], "tags": {"highway": "footway"}, "geometry": line(&[(-5.0, 40.0), (20.0, 40.0)])});
    let bare = piece(vec![road(), path]);
    assert!(!bare.streets.is_empty() && bare.streets.iter().all(|s| s.key.as_str().starts_with("s:s1:")), "{:?}", bare.streets);
}
