//! Deriving the piece of a cell on the background thread (`fm-derive` in a Web Worker): the street engine runs there, the map keeps
//! moving. Where a browser has no worker the same derivation runs here (a map it cannot draw: MapLibre needs workers itself). An opened Gebiet stays laid out
//! there, for the tiles the map asks for (`fm-tiles`).
use super::ground::Ground;
use fm_domain::map::CellId;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/derive.js")]
extern "C" {
    fn supported() -> bool;
    #[wasm_bindgen(catch, js_name = derive)]
    async fn derive_there(answer: Option<js_sys::Uint8Array>, x: i32, y: i32) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = ground)]
    async fn ground_there(place: u32, names: &str, ring: &str, pieces: js_sys::Array) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = onLost)]
    fn on_lost(callback: &js_sys::Function);
    /// The statuses of the Gebiet laid out at `place`, in the order of its field: for the tiles made from now on.
    pub fn mark(place: u32, houses: &[u8], streets: &[u8]);
    /// Which Gebiete the tiles show from now on.
    pub fn show(places: &[u32]);
    pub fn lift(place: u32);
}

/// How often everything is laid out again after the background thread died. What kills it every time must not go on for ever.
const LOST_AT_MOST: u32 = 5;

thread_local!(static LOST: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });

/// Why a Gebiet could not be opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failed {
    /// Its pieces cannot be used: they will not get better.
    Unusable,
    /// The background thread died over it, or over something else: worth another try.
    Lost,
}

/// What a job that came to nothing says. A thread that keeps dying is no reason to go on trying.
fn failed(error: &JsValue) -> Failed {
    let lost = js_sys::Reflect::get(error, &"lost".into()).is_ok_and(|v| v.is_truthy());
    if lost && LOST.get() <= LOST_AT_MOST {
        Failed::Lost
    } else {
        Failed::Unusable
    }
}

/// Call `f` when the background thread died, and with it everything laid out there.
pub fn when_lost(mut f: impl FnMut() + 'static) {
    let f = Closure::<dyn FnMut()>::new(move || {
        fm_diag::count("engine.lost", 1);
        LOST.set(LOST.get() + 1);
        if LOST.get() <= LOST_AT_MOST {
            f();
        }
    });
    on_lost(f.as_ref().unchecked_ref());
    f.forget();
}

/// A place nothing was ever laid at, so that a number on the map can never mean two houses.
fn new_place() -> u32 {
    thread_local!(static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
    NEXT.with(|n| n.replace(n.get() + 1))
}

/// A Gebiet from the bytes of its pieces, each checked against its name, cut to its outline; with the derivation that made them. The
/// pieces of a cell can be megabytes, the Gebiet a few dozen houses: the reading and cutting run on the background thread, only the
/// small result comes back.
pub async fn ground(named: &[(String, std::rc::Rc<Vec<u8>>)], ring: &[[f64; 2]]) -> Result<(Ground, String), Failed> {
    let started = crate::diag::now();
    let bytes: usize = named.iter().map(|(_, b)| b.len()).sum();
    let place = new_place();
    let out = ground_in(place, named, ring).await;
    let ms = crate::diag::now() - started;
    match &out {
        Ok((field, _)) => {
            fm_diag::count("engine.ground", 1);
            fm_diag::observe("engine.ground_ms", ms);
            fm_diag::observe("engine.pieces.bytes", bytes as f64);
            fm_diag::emit(
                fm_diag::Level::Info,
                "engine",
                None,
                "Gebiet geöffnet",
                &[
                    ("ms", ms.round().into()),
                    ("pieces", named.len().into()),
                    ("bytes", bytes.into()),
                    ("houses", field.houses.len().into()),
                    ("streets", field.streets.len().into()),
                    ("worker", supported().into()),
                ],
            );
        }
        Err(_) => {
            fm_diag::count("engine.ground.failed", 1);
            fm_diag::emit(
                fm_diag::Level::Error,
                "engine",
                Some("engine.ground.failed"),
                "Gebiet ließ sich nicht öffnen",
                &[("pieces", named.len().into()), ("bytes", bytes.into())],
            );
        }
    }
    out.map(|(field, engine)| (Ground::new(place, field), engine))
}

async fn ground_in(place: u32, named: &[(String, std::rc::Rc<Vec<u8>>)], ring: &[[f64; 2]]) -> Result<(fm_field::Field, String), Failed> {
    use Failed::Unusable;
    if !supported() {
        let pieces: Vec<(&str, &[u8])> = named.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
        return fm_maps::ground(&pieces, ring).map_err(|_| Unusable);
    }
    let names = serde_json::to_string(&named.iter().map(|(n, _)| n).collect::<Vec<_>>()).map_err(|_| Unusable)?;
    let ring = serde_json::to_string(ring).map_err(|_| Unusable)?;
    let pieces = js_sys::Array::new();
    for (_, bytes) in named {
        pieces.push(&js_sys::Uint8Array::from(bytes.as_slice()));
    }
    let text = ground_there(place, &names, &ring, pieces).await.map_err(|e| failed(&e))?.as_string().ok_or(Unusable)?;
    let mut v: serde_json::Value = serde_json::from_str(&text).map_err(|_| Unusable)?;
    let engine = v["engine"].as_str().unwrap_or_default().to_string();
    Ok((serde_json::from_value(v["field"].take()).map_err(|_| Unusable)?, engine))
}

/// The sealed bytes of the piece of `cell` and their name. `answer`: the bytes of the source's answer; `None` for the made-up source.
pub async fn sealed(answer: Option<&[u8]>, cell: CellId) -> Result<(Vec<u8>, String), ()> {
    let started = crate::diag::now();
    let source = answer.map_or(0, <[u8]>::len);
    let out = sealed_in(answer, cell).await;
    let ms = crate::diag::now() - started;
    match &out {
        Ok((bytes, _)) => {
            fm_diag::count("engine.derive", 1);
            fm_diag::observe("engine.derive_ms", ms);
            fm_diag::emit(
                fm_diag::Level::Info,
                "engine",
                None,
                "Kartenstück abgeleitet",
                &[("ms", ms.round().into()), ("source_bytes", source.into()), ("piece_bytes", bytes.len().into())],
            );
        }
        Err(()) => {
            fm_diag::count("engine.derive.failed", 1);
            fm_diag::emit(
                fm_diag::Level::Error,
                "engine",
                Some("engine.derive.failed"),
                "Kartenstück ließ sich nicht ableiten",
                &[("source_bytes", source.into())],
            );
        }
    }
    out
}

async fn sealed_in(answer: Option<&[u8]>, cell: CellId) -> Result<(Vec<u8>, String), ()> {
    if !supported() {
        return here(answer, cell);
    }
    let got = derive_there(answer.map(js_sys::Uint8Array::from), cell.x, cell.y).await.map_err(|_| ())?;
    let bytes = js_sys::Reflect::get(&got, &"bytes".into()).map_err(|_| ())?;
    let name = js_sys::Reflect::get(&got, &"name".into()).ok().and_then(|n| n.as_string()).ok_or(())?;
    Ok((js_sys::Uint8Array::new(&bytes).to_vec(), name))
}

fn here(answer: Option<&[u8]>, cell: CellId) -> Result<(Vec<u8>, String), ()> {
    let answer = match answer {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|_| ())?,
        None => fm_maps::made_up::for_cell(cell),
    };
    let (bytes, name) = fm_maps::derive(&answer, cell).map_err(|_| ())?.seal();
    Ok((bytes, name))
}
