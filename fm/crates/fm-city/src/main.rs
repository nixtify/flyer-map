//! `fm-city <extract.osm.pbf> <folder> [<west> <south> <east> <north>]`: prepares the map of a city (docs/ARCHITEKTUR.md §5).
use fm_city::{prepare, Area, Extract, Failure, Shelf};
use std::{path::Path, process::ExitCode};

const USAGE: &str = "fm-city <extract.osm.pbf> <folder> [<west> <south> <east> <north>]

Without a box, the whole box of the extract is prepared. That is right only for an extract cut to a rectangle (BBBike). One cut along a
border (Geofabrik) has parts of its box empty and does not say so: name a box that lies inside the border.";

fn run(extract: &str, folder: &str, area: Option<Area>) -> Result<(), Failure> {
    let extract = Extract::open(Path::new(extract))?;
    let mut shelf = Shelf::open(Path::new(folder))?;
    let report = prepare(&extract, area, &mut shelf)?;
    shelf.close()?;
    print!("map data of {}\n{report}", extract.stand);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let area = args.get(2..).unwrap_or_default().iter().map(|a| a.parse::<f64>().ok()).collect::<Option<Vec<f64>>>();
    let result = match (&args[..], area.as_deref()) {
        ([extract, folder], _) => run(extract, folder, None),
        ([extract, folder, ..], Some(&[w, s, e, n])) => run(extract, folder, Some([w, s, e, n])),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{failure}");
            ExitCode::FAILURE
        }
    }
}
