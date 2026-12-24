//! Format 2 loses nothing, says the same content in the same bytes, and takes any bytes without falling over.
use fm_domain::{map::CellId, Key};
use fm_field::Address;
use fm_maps::{derive, made_up, name_of, MapError, Piece, PieceHouse, PieceStreet, HEAD};

const CELL: CellId = CellId { x: 433, y: 2560 };

/// Coordinates that are whole steps of 1e-7 degrees, as OpenStreetMap has them.
fn p(x: i64, y: i64) -> [f64; 2] {
    [(130_000_000 + x) as f64 / 1e7, (512_000_000 + y) as f64 / 1e7]
}
fn street(id: &str, name: &str, line: &[[f64; 2]], path: bool) -> PieceStreet {
    PieceStreet { key: Key::segment(id), name: name.into(), line: line.to_vec(), path }
}
fn house(id: &str, street: Option<&str>) -> PieceHouse {
    let ring = vec![p(100, 100), p(200, 100), p(200, 200), p(100, 200), p(100, 100)];
    PieceHouse { key: Key::house(id), at: p(150, 150), ring, holes: vec![], street: street.map(Key::segment), number: "5a".into(), addr: None, more: vec![] }
}
fn square(x: i64, y: i64) -> Vec<[f64; 2]> {
    vec![p(x - 300, y - 300), p(x + 300, y - 300), p(x + 300, y + 300), p(x - 300, y + 300), p(x - 300, y - 300)]
}

/// Everything a piece can hold, ordinary and odd.
fn odd() -> Piece {
    let streets = vec![
        street("s7:12~0", "Marktstraße", &[p(0, 0), p(50, 5)], false),
        street("s7:12~1", "Marktstraße", &[p(50, 5), p(90, -70)], false),
        street("s7:12~5", "Marktstraße", &[p(400, 5), p(900, 7), p(901, 7)], false),
        street("s7:12#2~0", "Marktstraße", &[p(1, 1), p(2, 2)], false),
        street("s7:40", "", &[p(-5000, 3), p(2, 2)], true),
        street("s7:41", "Marktstraße", &[], false),
        street("s7:13.0050000,51.2010000~3", "Am Wall", &[p(1, 1), p(1, 1)], true),
        street("some-other~01", "Am Wall", &[p(9, 9)], false),
    ];
    let mut houses = vec![
        house("h5", Some("s7:12~1")),
        house("r5", Some("s7:12~1")),
        house("a5", Some("s7:40")),
        house("a6", None),
        house("h9223372036854775807", Some("s99:99~9")),
        house("h-9223372036854775808", None),
        house("h007", Some("s7:12~1")),
        house("w1", Some("s7:13.0050000,51.2010000~3")),
    ];
    houses[0].addr = Some("Am Wall".into());
    houses[0].more = vec![Address { street: None, number: "7".into() }, Address { street: Some("Marktstraße".into()), number: "Ä 2".into() }];
    houses[1].holes = vec![vec![p(120, 120), p(140, 120), p(140, 140), p(120, 120)], vec![]];
    (houses[2].at, houses[2].ring) = (p(77, 78), square(77, 78));
    (houses[3].at, houses[3].ring) = (p(77, 78), square(78, 78)); // off by a step: not the square of its place
    houses[4].ring = vec![p(1, 1), p(2, 2), p(3, 1)]; // not closed
    houses[5].ring = vec![];
    houses[6].ring = vec![p(1, 1)];
    houses[7].number = String::new();
    Piece { cell: CELL, engine: "engine-v9/maps-9".into(), streets, houses }
}

fn sorted(mut piece: Piece) -> Piece {
    piece.streets.sort_by(|a, b| a.key.cmp(&b.key));
    piece.houses.sort_by(|a, b| a.key.cmp(&b.key));
    piece
}
fn read(bytes: &[u8]) -> Result<Piece, MapError> {
    Piece::read(bytes, &name_of(bytes))
}

#[test]
fn everything_a_piece_holds_comes_back() {
    let piece = odd();
    let bytes = piece.bytes();
    let back = read(&bytes).unwrap();
    assert_eq!(sorted(back.clone()), sorted(piece));
    assert_eq!(back.bytes(), bytes, "and says the same again");
    for cell in [CellId { x: -200, y: -300 }, CellId { x: 0, y: 0 }, CELL] {
        let empty = Piece { cell, engine: String::new(), streets: vec![], houses: vec![] };
        assert_eq!(read(&empty.bytes()), Ok(empty));
    }
}

#[test]
fn a_real_derivation_comes_back_to_the_step() {
    let step = |p: &[f64; 2]| p.map(|x| (x * 1e7).round() / 1e7);
    let mut piece = derive(&made_up::for_cell(CELL), CELL).unwrap();
    assert!(piece.houses.len() > 1000);
    let bytes = piece.bytes();
    for s in &mut piece.streets {
        s.line = s.line.iter().map(step).collect();
    }
    for h in &mut piece.houses {
        h.at = step(&h.at);
        h.ring = h.ring.iter().map(step).collect();
    }
    assert_eq!(sorted(read(&bytes).unwrap()), sorted(piece.clone()));
    assert!(bytes.len() < 60 * piece.houses.len(), "{} bytes for {} houses", bytes.len(), piece.houses.len());
}

#[test]
fn neither_the_order_nor_the_last_digits_change_the_bytes() {
    let bytes = odd().bytes();
    for turn in 1..8 {
        let mut other = odd();
        other.streets.rotate_left(turn);
        other.houses.rotate_left(turn);
        other.houses.reverse();
        for h in &mut other.houses {
            h.at = h.at.map(|x| x + 1e-10);
            h.ring.iter_mut().for_each(|p| *p = p.map(|x| x - 1e-10));
        }
        assert_eq!(other.bytes(), bytes);
    }
}

#[test]
fn a_piece_cut_short_or_followed_by_more_is_none() {
    let bytes = odd().bytes();
    for end in HEAD.len()..bytes.len() {
        assert_eq!(read(&bytes[..end]), Err(MapError::Unreadable), "{end} of {}", bytes.len());
    }
    assert_eq!(read(&[&bytes[..], &[0]].concat()), Err(MapError::Unreadable));
}

#[test]
fn any_bytes_are_read_or_refused_without_harm() {
    let good = odd().bytes();
    // every byte replaced by the ones that claim most: a huge number, a sign, an end
    for at in HEAD.len()..good.len() {
        for with in [0, 1, 127, 128, 255] {
            let mut bad = good.clone();
            bad[at] = with;
            let _ = read(&bad);
        }
    }
    // numbers that promise more than there is
    for claim in [&[255u8; 9][..], &[255; 12], &[255, 255, 255, 255, 15]] {
        for before in [&[][..], &[0, 0, 0], &[0, 0, 0, 0], &[0, 0, 0, 0, 0]] {
            assert_eq!(read(&[HEAD, before, claim, &[1]].concat()), Err(MapError::Unreadable));
        }
    }
    // a text longer than any map data has: each street could name it again
    let mut long = Piece { engine: "x".repeat(1025), ..odd() };
    assert_eq!(read(&long.bytes()), Err(MapError::Unreadable));
    long.engine.pop();
    assert!(read(&long.bytes()).is_ok());
    // noise, always the same
    let mut seed = 7u64;
    for _ in 0..20_000 {
        let mut noise = HEAD.to_vec();
        noise.extend([0, 0, 0, 1, 1, b'A']);
        for _ in 0..40 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            noise.push((seed >> 59) as u8);
        }
        let _ = read(&noise);
    }
}

/// The bytes the flow against the real edge uploads by hand (scripts/fm-e2e/edge-flow.mjs).
#[test]
fn the_smallest_piece_is_these_bytes() {
    let piece = Piece { cell: CELL, engine: "e2e".into(), streets: vec![], houses: vec![] };
    assert_eq!(piece.bytes(), [&b"FMK\x02\x03e2e"[..], &[0xe2, 0x06, 0x80, 0x28, 0, 0, 0]].concat());
}
