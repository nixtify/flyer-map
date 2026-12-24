//! The Sondermarker on the map: a point each, coloured by whether somebody has seen to it.
use super::layers::collection;
use fm_domain::{note::PinStatus, Key, Notiz};
use fm_field::Field;
use serde_json::json;

pub fn pin_color(status: PinStatus) -> &'static str {
    match status {
        PinStatus::Open => "#c77dff",
        PinStatus::Done => "#3ee0b8",
    }
}

/// The Sondermarker among these notes: at their point or house, or in the middle of their street piece. One on a whole Gebiet has no place of its own.
pub fn pins<'a>(field: &Field, notes: impl IntoIterator<Item = &'a Notiz>) -> String {
    let at = |key: &Key| {
        let house = field.houses.iter().find(|h| &h.key == key).map(|h| h.at);
        house.or_else(|| field.streets.iter().find(|s| &s.key == key).and_then(|s| s.line.get(s.line.len() / 2).copied()))
    };
    let features = notes.into_iter().filter(|n| !n.deleted).filter_map(|n| {
        let pin = n.pin.as_ref()?;
        let at = pin.punkt.map(|p| p.at()).or_else(|| at(&n.key))?;
        Some(json!({"type": "Feature", "properties": {"key": n.id.as_str(), "color": pin_color(pin.status)}, "geometry": {"type": "Point", "coordinates": at}}))
    });
    collection(features.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_domain::{
        note::{Pin, PinArt, Punkt},
        BlattId, GebietId, NoteId, OpId,
    };
    use serde_json::Value;

    #[test]
    fn a_sondermarker_stands_at_its_point_its_house_or_the_middle_of_its_street() {
        let field = Field {
            houses: vec![fm_field::House {
                key: Key::house("1"),
                at: [1.0, 2.0],
                ring: vec![],
                street: None,
                number: "1".into(),
                addr: None,
                more: Vec::new(),
                holes: Vec::new(),
            }],
            streets: vec![fm_field::Street { key: Key::segment("s"), name: "A".into(), line: vec![[0.0, 0.0], [5.0, 5.0], [9.0, 9.0]], path: false }],
        };
        let note = |id: &str, key: Key, pin: Option<(PinStatus, Option<Punkt>)>, deleted: bool| Notiz {
            id: NoteId::new(id),
            key,
            blatt: BlattId::own(&GebietId::new("g")),
            flag: None,
            text: String::new(),
            rev: OpId::new("x"),
            deleted,
            by: "a".into(),
            pin: pin.map(|(status, punkt)| Pin { art: PinArt::Vergessen, title: String::new(), punkt, status }),
        };
        let open = Some((PinStatus::Open, None));
        let notes = [
            note("p1", Key::house("1"), Some((PinStatus::Done, None)), false),
            note("p2", Key::segment("s"), open, false),
            note("p3", Key::new("a:g"), Some((PinStatus::Open, Some(Punkt::new([3.5, 4.25])))), false),
            note("whole", Key::new("a:g"), open, false),
            note("no pin", Key::house("1"), None, false),
            note("gone", Key::house("1"), open, true),
            note("elsewhere", Key::house("9"), open, false),
        ];
        let v: Value = serde_json::from_str(&pins(&field, &notes)).unwrap();
        let of = |f: &Value| (f["properties"]["key"].clone(), f["geometry"]["coordinates"].clone(), f["properties"]["color"].clone());
        let got: Vec<_> = v["features"].as_array().unwrap().iter().map(of).collect();
        let (open, done) = (json!(pin_color(PinStatus::Open)), json!(pin_color(PinStatus::Done)));
        assert_eq!(
            got,
            [(json!("p1"), json!([1.0, 2.0]), done.clone()), (json!("p2"), json!([5.0, 5.0]), open.clone()), (json!("p3"), json!([3.5, 4.25]), open.clone())]
        );
        assert_ne!(open, done);
    }
}
