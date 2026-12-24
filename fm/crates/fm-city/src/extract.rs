//! An extract of OpenStreetMap (`.osm.pbf`): what it covers, of which day it is, and the roads, buildings and addresses in it.
use crate::{day, Area};
use fm_pack::{Gather, LngLat, Member, PackStats, RawOsm};
use osmpbf::{BlobDecode, BlobReader, Element, ElementReader, RelMemberType};
use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum Failure {
    /// The file is no extract, or broken.
    Extract(osmpbf::Error),
    /// The extract does not say what it must.
    Missing(&'static str),
    Files(std::io::Error),
    /// A file on the shelf is not what lies there.
    Shelf(PathBuf),
    Derive(fm_maps::MapError),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Extract(e) => write!(f, "cannot read the extract: {e}"),
            Failure::Missing(what) => write!(f, "the extract does not say {what}"),
            Failure::Files(e) => write!(f, "cannot write: {e}"),
            Failure::Shelf(path) => write!(f, "{} is not a list of prepared cells", path.display()),
            Failure::Derive(e) => write!(f, "cannot derive: {e:?}"),
        }
    }
}
impl From<osmpbf::Error> for Failure {
    fn from(e: osmpbf::Error) -> Self {
        Failure::Extract(e)
    }
}
impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        Failure::Files(e)
    }
}

pub struct Extract {
    path: PathBuf,
    /// The box the extract was cut to. One cut along a border leaves parts of its box empty: name a box inside the border then.
    pub area: Area,
    /// The day of the data.
    pub stand: String,
}

type Tags = Vec<(String, String)>;

fn tags_of<'a>(tags: impl Iterator<Item = (&'a str, &'a str)>) -> Tags {
    tags.map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// A way or a relation as the file has it, by the ids of what it is made of.
struct Drawn<P> {
    id: i64,
    tags: Tags,
    parts: Vec<P>,
}

impl Extract {
    pub fn open(path: &Path) -> Result<Extract, Failure> {
        let first = BlobReader::from_path(path)?.next().ok_or(Failure::Missing("anything"))??;
        let BlobDecode::OsmHeader(header) = first.decode()? else { return Err(Failure::Missing("what it is")) };
        let area = header.bbox().map(|b| [b.left, b.bottom, b.right, b.top]).ok_or(Failure::Missing("which box it covers"))?;
        let stand = header.osmosis_replication_timestamp().map(day::of).ok_or(Failure::Missing("of which day it is"))?;
        Ok(Extract { path: path.to_path_buf(), area, stand })
    }

    fn each(&self, f: impl for<'a> FnMut(Element<'a>)) -> Result<(), Failure> {
        Ok(ElementReader::from_path(&self.path)?.for_each(f)?)
    }

    /// The file is read three times, each time for what the last one asked for: only the points in use are kept, not all of a city.
    pub fn read(&self) -> Result<(RawOsm, PackStats), Failure> {
        let mut gather = Gather::default();
        let mut relations: Vec<Drawn<(i64, bool)>> = Vec::new();
        self.each(|e| {
            if let Element::Relation(r) = e {
                if r.tags().any(|(k, _)| k == "building") {
                    let ways = r.members().filter(|m| m.member_type == RelMemberType::Way);
                    let parts = ways.map(|m| (m.member_id, m.role().is_ok_and(|role| role == "inner"))).collect();
                    relations.push(Drawn { id: r.id(), tags: tags_of(r.tags()), parts });
                }
            }
        })?;
        let walls: HashSet<i64> = relations.iter().flat_map(|r| r.parts.iter().map(|p| p.0)).collect();
        let mut ways: Vec<Drawn<i64>> = Vec::new();
        self.each(|e| {
            if let Element::Way(w) = e {
                if walls.contains(&w.id()) || w.tags().any(|(k, _)| k == "highway" || k == "building") {
                    ways.push(Drawn { id: w.id(), tags: tags_of(w.tags()), parts: w.refs().collect() });
                }
            }
        })?;
        let mut points: HashMap<i64, Option<LngLat>> = ways.iter().flat_map(|w| w.parts.iter().map(|n| (*n, None))).collect();
        let mut point = |id: i64, at: LngLat, tags: Tags| {
            if let Some(place) = points.get_mut(&id) {
                *place = Some(at);
            }
            gather.node(id as f64, tags, at);
        };
        self.each(|e| match e {
            Element::Node(n) => point(n.id(), [n.lon(), n.lat()], tags_of(n.tags())),
            Element::DenseNode(n) => point(n.id(), [n.lon(), n.lat()], tags_of(n.tags())),
            _ => {}
        })?;
        // a way that leaves the extract lacks points; drawn without them it would run where there is nothing
        let line = |w: &Drawn<i64>| w.parts.iter().map(|n| points.get(n).copied().flatten()).collect::<Option<Vec<LngLat>>>();
        let mut lines: HashMap<i64, Vec<LngLat>> = HashMap::new();
        for w in ways {
            let Some(line) = line(&w) else {
                gather.drop("way_leaves_the_extract");
                continue;
            };
            if walls.contains(&w.id) {
                lines.insert(w.id, line.clone());
            }
            gather.way(w.id as f64, w.tags, line, Some(w.parts.into()));
        }
        for r in relations {
            if r.parts.iter().any(|(way, _)| !lines.contains_key(way)) {
                gather.drop("relation_leaves_the_extract");
                continue;
            }
            let members = r.parts.iter().filter_map(|(way, inner)| Some(Member { way: *way as f64, inner: *inner, line: lines.get(way)?.clone() }));
            gather.relation(r.id as f64, r.tags, members.collect());
        }
        Ok(gather.finish())
    }
}
