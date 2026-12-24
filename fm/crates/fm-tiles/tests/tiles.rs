//! What is laid on the sheet comes out of its tiles: read back with a reader of the format of its own, every house and street piece where
//! it stands, with its number and status.
use fm_domain::Key;
use fm_field::{Field, House, Street};
use fm_tiles::{number, Sheet, FIRST_ZOOM, LAST_ZOOM};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
struct Feature {
    id: u64,
    kind: u64,
    props: BTreeMap<String, u64>,
    points: Vec<[i64; 2]>,
    /// The points of each path of its own.
    paths: Vec<Vec<[i64; 2]>>,
    closed: bool,
}

/// The fields of a message: number, and its value or its bytes.
fn fields(mut b: &[u8]) -> Vec<(u64, u64, &[u8])> {
    let mut out = vec![];
    while !b.is_empty() {
        let head = varint(&mut b);
        let v = varint(&mut b);
        match head & 7 {
            0 => out.push((head >> 3, v, &b[..0])),
            2 => {
                let (inner, rest) = b.split_at(v as usize);
                out.push((head >> 3, 0, inner));
                b = rest;
            }
            other => panic!("wire type {other}"),
        }
    }
    out
}

fn varint(b: &mut &[u8]) -> u64 {
    let (mut v, mut shift) = (0, 0);
    loop {
        let byte = b[0];
        *b = &b[1..];
        v |= u64::from(byte & 127) << shift;
        if byte < 128 {
            return v;
        }
        shift += 7;
    }
}

fn varints(mut b: &[u8]) -> Vec<u64> {
    let mut out = vec![];
    while !b.is_empty() {
        out.push(varint(&mut b));
    }
    out
}

fn read(tile: &[u8]) -> BTreeMap<String, Vec<Feature>> {
    let mut layers = BTreeMap::new();
    for (_, _, layer) in fields(tile) {
        let all = fields(layer);
        let of = |no: u64| all.iter().filter(move |f| f.0 == no);
        let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
        let keys: Vec<String> = of(3).map(|f| text(f.2)).collect();
        let values: Vec<u64> = of(4).map(|f| fields(f.2)[0].1).collect();
        assert_eq!((of(15).next().unwrap().1, of(5).next().unwrap().1), (2, 4096));
        let features = of(2).map(|f| {
            let mut out = Feature::default();
            for (no, v, b) in fields(f.2) {
                match no {
                    1 => out.id = v,
                    2 => out.props = varints(b).chunks(2).map(|t| (keys[t[0] as usize].clone(), values[t[1] as usize])).collect(),
                    3 => out.kind = v,
                    _ => {
                        let mut g = varints(b).into_iter();
                        let mut at = [0i64; 2];
                        while let Some(c) = g.next() {
                            if c & 7 == 7 {
                                out.closed = true;
                                continue;
                            }
                            for _ in 0..c >> 3 {
                                at = at.map(|a| {
                                    let v = g.next().unwrap();
                                    a + ((v >> 1) as i64 ^ -((v & 1) as i64))
                                });
                                if c & 7 == 1 {
                                    out.paths.push(vec![]);
                                }
                                out.points.push(at);
                                out.paths.last_mut().unwrap().push(at);
                            }
                        }
                    }
                }
            }
            out
        });
        layers.insert(text(of(1).next().unwrap().2), features.collect());
    }
    layers
}

/// Where a place lies: the tile of zoom `z`, and the units in it.
fn at(p: [f64; 2], z: u8) -> ([u32; 2], [f64; 2]) {
    let n = f64::from(1u32 << z);
    let lat = p[1].to_radians();
    let w = [(p[0] + 180.0) / 360.0 * n, (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * n];
    (w.map(|v| v as u32), w.map(|v| v.fract() * 4096.0))
}

fn house(n: usize, at: [f64; 2], street: Option<u32>) -> House {
    let (w, h) = (0.00008, 0.00005);
    let ring = [[-w, -h], [w, -h], [w, h], [-w, h], [-w, -h]].map(|d| [at[0] + d[0], at[1] + d[1]]).to_vec();
    House { key: Key::house(&n.to_string()), at, ring, street, number: String::new(), addr: None, more: Vec::new(), holes: Vec::new() }
}

/// Houses every 40 m, over several tiles of the last zoom. Two pieces are a street: every third has no house, the others one or two.
fn town(houses: usize) -> Field {
    let mut field = Field::default();
    for n in 0..houses {
        let (x, y) = ((n % 40) as f64, (n / 40) as f64);
        let p = [13.0 + x * 0.0006, 51.2 + y * 0.00037];
        field.streets.push(Street {
            key: Key::segment(&format!("{}~{}", n / 2, n % 2)),
            name: String::new(),
            line: vec![p, [p[0] + 0.0006, p[1]]],
            path: false,
        });
        field.houses.push(house(n, [p[0] + 0.0003, p[1] + 0.0001], (n / 2 % 3 == 1 || n / 2 % 3 == 2 && n % 2 == 0).then_some(n as u32)));
    }
    field
}

fn tiles_of(field: &Field, z: u8) -> BTreeSet<[u32; 2]> {
    let around = |p: [f64; 2]| at(p, z).0;
    field.houses.iter().flat_map(|h| h.ring.iter()).chain(field.streets.iter().flat_map(|s| s.line.iter())).map(|p| around(*p)).collect()
}

#[test]
fn every_house_and_street_piece_stands_in_the_tiles_it_touches() {
    let field = town(800);
    let mut sheet = Sheet::default();
    sheet.lay(3, &field);
    sheet.show(&[3]);
    for z in FIRST_ZOOM..=LAST_ZOOM {
        let read: BTreeMap<_, _> = tiles_of(&field, z).into_iter().map(|t| (t, read(&sheet.tile(z, t[0], t[1])))).collect();
        let near = |points: &[[i64; 2]], p: [f64; 2]| points.iter().any(|q| (q[0] as f64 - p[0]).abs() <= 1.0 && (q[1] as f64 - p[1]).abs() <= 1.0);
        let find = |p: [f64; 2], layer: &str, n: usize| {
            let (t, inside) = at(p, z);
            let f = read[&t].get(layer).and_then(|l| l.iter().find(|f| f.id == number(3, n as u32))).unwrap_or_else(|| panic!("z{z} {layer} {n}"));
            assert!(near(&f.points, inside), "z{z} {layer} {n}: {:?} is not at {inside:?}", f.points);
            (f.kind, f.closed, f.points.len())
        };
        for (n, h) in field.houses.iter().enumerate() {
            if z >= 16 {
                h.ring.iter().for_each(|p| assert_eq!(find(*p, "houses", n), (3, true, 4)));
            } else {
                assert_eq!(find(h.at, "dots", n), (1, false, 1));
            }
        }
        for (n, s) in field.streets.iter().enumerate().filter(|_| z >= 14) {
            s.line.iter().for_each(|p| assert_eq!(find(*p, "streets", n), (2, false, 2)));
        }
        // and little is in a tile it does not belong to: only what stands out over the edge
        let dots: usize = read.values().filter_map(|t| t.get("dots")).map(Vec::len).sum();
        assert!(z >= 16 || (800..=808).contains(&dots), "z{z}: {dots} dots drawn");
    }
}

#[test]
fn a_tile_carries_the_statuses_and_which_street_has_no_house() {
    let field = town(40);
    let mut sheet = Sheet::default();
    sheet.lay(0, &field);
    sheet.show(&[0]);
    let status: Vec<u8> = (0..40).map(|n| (n % 4) as u8).collect();
    let turned: Vec<u8> = status.iter().map(|s| 3 - s).collect();
    assert!(sheet.mark(0, &status, &turned));
    assert!(!sheet.mark(0, &status[1..], &turned), "a list of another field");
    assert!(!sheet.mark(7, &status, &turned), "nothing lies there");
    let mut seen = BTreeSet::new();
    for t in tiles_of(&field, 14) {
        for (layer, features) in read(&sheet.tile(14, t[0], t[1])) {
            for f in features {
                let n = f.id as usize;
                let want = if layer == "dots" { status[n] } else { turned[n] };
                assert_eq!(f.props.get("s").copied().unwrap_or(0), u64::from(want), "{layer} {n}");
                assert_eq!(f.props.contains_key("bare"), layer == "streets" && (n / 2).is_multiple_of(3), "{layer} {n}");
                seen.insert((layer.clone(), n));
            }
        }
    }
    assert_eq!(seen.len(), 80);
    sheet.lay(0, &field);
    let [x, y] = at(field.houses[1].at, 14).0;
    assert!(read(&sheet.tile(14, x, y))["dots"].iter().all(|f| f.props.is_empty()), "laid anew it is open again");
}

#[test]
fn gebiete_share_a_tile_and_leave_it_apart() {
    let (a, mut b) = (town(40), town(40));
    b.houses.iter_mut().for_each(|h| h.at[1] += 0.0002);
    let mut sheet = Sheet::default();
    sheet.lay(1, &a);
    sheet.lay(2, &b);
    sheet.show(&[1, 2]);
    let [x, y] = at(a.houses[0].at, 14).0;
    let ids = |s: &Sheet| read(&s.tile(14, x, y)).get("dots").map_or(BTreeSet::new(), |l| l.iter().map(|f| f.id).collect());
    assert!(ids(&sheet).contains(&number(1, 0)) && ids(&sheet).contains(&number(2, 0)));
    sheet.show(&[2]);
    assert!(!ids(&sheet).contains(&number(1, 0)) && ids(&sheet).contains(&number(2, 0)));
    sheet.show(&[]);
    assert!(sheet.tile(14, x, y).is_empty());
}

#[test]
fn what_is_no_tile_is_empty_and_a_house_too_small_for_the_grid_is_left_out() {
    let mut field = town(1);
    let p = field.houses[0].at;
    field.houses[0].ring = vec![p, [p[0] + 1e-8, p[1]], [p[0], p[1] + 1e-8], p];
    let mut sheet = Sheet::default();
    sheet.lay(0, &field);
    sheet.show(&[0]);
    let [x, y] = at(p, 16).0;
    assert!(!read(&sheet.tile(16, x, y)).contains_key("houses"));
    for (z, x, y) in [(11, 0, 0), (17, 0, 0), (12, 4096, 0), (12, 0, u32::MAX), (16, 1, 1)] {
        assert!(sheet.tile(z, x, y).is_empty(), "{z}/{x}/{y}");
    }
    sheet.lay(0, &Field::default());
    assert!(sheet.tile(16, x, y).is_empty());
}

/// Twice the area of an outline in the units of the tile; positive when it runs clockwise on the screen.
fn area(path: &[[i64; 2]]) -> i64 {
    (0..path.len()).map(|i| (path[i], path[(i + 1) % path.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum()
}

/// A block of `long` by `wide` metres, turned a little, with a courtyard half its size.
fn block(long: f64, wide: f64) -> House {
    let mut out = house(0, [13.0, 51.2], None);
    let ring = |part: f64| {
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0]].map(|[x, y]: [f64; 2]| {
            let (x, y) = (x * long / 2.0 * part, y * wide / 2.0 * part);
            let (sin, cos) = 0.5f64.sin_cos();
            [13.0 + (x * cos - y * sin) / 69_800.0, 51.2 + (x * sin + y * cos) / 111_300.0]
        })
    };
    (out.ring, out.holes) = (ring(1.0).to_vec(), vec![ring(0.5).to_vec()]);
    out
}

#[test]
fn a_long_building_is_cut_to_each_tile_and_whole_in_all_of_them() {
    let mut field = Field { houses: vec![block(600.0, 60.0)], streets: vec![] };
    field.streets.push(Street { key: Key::segment("s"), name: String::new(), line: vec![field.houses[0].ring[0], field.houses[0].ring[2]], path: false });
    let mut sheet = Sheet::default();
    sheet.lay(0, &field);
    sheet.show(&[0]);
    let whole = |z: u8| {
        let [x, y] = at([13.0, 51.2], z).0;
        let mut inside = 0;
        for (x, y) in (x - 4..=x + 4).flat_map(|x| (y - 4..=y + 4).map(move |y| (x, y))) {
            for f in read(&sheet.tile(z, x, y)).values().flatten() {
                // the map keeps a place in sixteen bits, at twice our grid
                assert!(f.points.iter().flatten().all(|v| (-64..=4096 + 64).contains(v)), "z{z} {x} {y}: {:?}", f.points);
                if f.kind == 3 {
                    let [outline, courtyards @ ..] = &f.paths[..] else { panic!("no outline") };
                    assert!(area(outline) >= 0 && courtyards.iter().all(|c| area(c) <= 0), "a courtyard runs the other way round");
                    inside += 1;
                }
            }
        }
        inside
    };
    assert!(whole(16) >= 2 && whole(18) > whole(16), "a building of 600 m is in many tiles");
    // the middle of the building is courtyard, and the wall beside it is not
    let [x, y] = at([13.0, 51.2], 18).0;
    let tile = read(&sheet.tile(18, x, y));
    let [outline, courtyard] = &tile["houses"][0].paths[..] else { panic!("a building with one courtyard") };
    assert!(area(courtyard) < 0 && -area(courtyard) < area(outline), "{} in {}", area(courtyard), area(outline));
    assert_eq!(tile["streets"][0].points.len(), 2);
}

#[test]
fn every_courtyard_stays_open_in_every_tile() {
    // a tiny one, and one at each end: in the tile of the last the others are not
    let mut house = block(300.0, 30.0);
    let part = |ring: &[[f64; 2]], at: f64, size: f64| -> Vec<[f64; 2]> {
        let end = [0, 1].map(|i| (ring[1][i] - ring[0][i]) * at);
        ring.iter().map(|p| [0, 1].map(|i| house.at[i] + (p[i] - house.at[i]) * size + end[i])).collect()
    };
    let last = part(&house.ring, 0.4, 0.1);
    house.holes = vec![part(&house.ring, 0.0, 1e-5), part(&house.ring, -0.4, 0.1), last.clone()];
    let mut sheet = Sheet::default();
    sheet.lay(0, &Field { houses: vec![house], streets: vec![] });
    sheet.show(&[0]);
    let [x, y] = at([0, 1].map(|i| (last[0][i] + last[2][i]) / 2.0), 18).0;
    assert_eq!(read(&sheet.tile(18, x, y))["houses"][0].paths.len(), 2, "the outline and the courtyard at this end");
    let [x, y] = at([13.0, 51.2], 16).0;
    let most = (x - 1..=x + 1).filter_map(|x| read(&sheet.tile(16, x, y)).get("houses").map(|h| h[0].paths.len())).max();
    assert!(most >= Some(2), "{most:?}");
}

#[test]
fn what_begins_in_another_square_is_found() {
    // houses are looked up by the square their outline begins in: this one reaches over several
    let field = Field { houses: vec![block(9000.0, 40.0)], streets: vec![] };
    let mut sheet = Sheet::default();
    sheet.lay(0, &field);
    sheet.show(&[0]);
    for end in &field.houses[0].ring {
        let [x, y] = at(*end, 17).0;
        assert_eq!(read(&sheet.tile(17, x, y))["houses"].len(), 1, "{end:?}");
    }
}

#[test]
fn a_line_on_the_edge_is_drawn_by_both_tiles() {
    // a street just left of the edge between two tiles: half its width is seen in the right one
    let n = f64::from(1u32 << 16);
    let edge = (13.0f64 + 180.0) / 360.0 * n;
    let lng = (edge.floor() - 0.005) / n * 360.0 - 180.0;
    let mut field = town(0);
    field.streets.push(Street { key: Key::segment("s"), name: String::new(), line: vec![[lng, 51.2], [lng, 51.2002]], path: false });
    let mut sheet = Sheet::default();
    sheet.lay(0, &field);
    sheet.show(&[0]);
    let [x, y] = at([lng, 51.2], 16).0;
    assert_eq!([x, x + 1].map(|x| read(&sheet.tile(16, x, y))["streets"].len()), [1, 1]);
}

#[test]
fn no_two_gebiete_share_a_number() {
    assert!(number(1, 0) > number(0, 999_999) && number(2, 0) > number(1, 999_999));
    // a number on the map is a float: it must stay exact
    assert_eq!(number(u32::MAX, 1_000_000) as f64 as u64, number(u32::MAX, 1_000_000));
}
