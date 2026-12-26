//! How large Gebiete are.
use fm_domain::Gebiet;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Groesse {
    /// The ground inside the outline, in square metres.
    pub area_m2: f64,
    /// The streets in it, in metres; `None` where its map is not there, or was made before they were counted.
    pub streets_m: Option<u64>,
}

impl Groesse {
    pub fn of(gebiet: &Gebiet) -> Groesse {
        Groesse { area_m2: fm_area::area_m2(&gebiet.ring), streets_m: gebiet.map.as_ref().and_then(|m| m.streets_m).map(u64::from) }
    }

    /// All together; of how many streets that is only said when it is known of every one.
    pub fn sum(all: impl IntoIterator<Item = Groesse>) -> Groesse {
        let start = Groesse { area_m2: 0.0, streets_m: Some(0) };
        all.into_iter().fold(start, |sum, one| Groesse { area_m2: sum.area_m2 + one.area_m2, streets_m: sum.streets_m.zip(one.streets_m).map(|(a, b)| a + b) })
    }
}
