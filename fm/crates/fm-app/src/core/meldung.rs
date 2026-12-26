//! Meldungen on their way to the server: a fault or an idea somebody reported here. Each waits whole in IndexedDB, under who wrote it, until the
//! server has it: without the network that is later. The server decides whether it takes one; the id is made here, so that sending it again after a
//! lost answer reports nothing twice.
use super::{net, Core};
use fm_protocol::meldung::{BEREICHE, PER_DEVICE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashSet};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/store.js")]
extern "C" {
    fn supported() -> bool;
    #[wasm_bindgen(catch)]
    async fn put(key: &str, text: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn get(key: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn keys(prefix: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn remove(key: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = removePrefix)]
    async fn remove_prefix(prefix: &str) -> Result<JsValue, JsValue>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Art {
    Fehler,
    Idee,
}

/// Where it hurts, by the names of [`fm_protocol::meldung::BEREICHE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bereich {
    Karte,
    Markieren,
    Lauf,
    Abgleich,
    Einladen,
    Anmelden,
    /// Also one that only a newer server knows.
    #[serde(other)]
    Sonst,
}

impl Bereich {
    pub const ALL: [Bereich; 7] = [Bereich::Karte, Bereich::Markieren, Bereich::Lauf, Bereich::Abgleich, Bereich::Einladen, Bereich::Anmelden, Bereich::Sonst];

    pub fn key(self) -> &'static str {
        BEREICHE[self as usize]
    }
}

/// As the server takes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meldung {
    pub id: String,
    pub aktion_id: String,
    pub art: Art,
    pub text: String,
    pub version: String,
    pub geraet: String,
    pub written_at: u64,
    pub log: Option<String>,
    // (one that has waited since before these two were there does not have them)
    #[serde(default)]
    pub bereich: Option<Bereich>,
    #[serde(default)]
    pub schwer: bool,
    /// A JPEG in base64.
    #[serde(default)]
    pub bild: Option<String>,
}

/// What became of a Meldung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    /// The server has it.
    Sent,
    /// It waits on the device for the network.
    Offline,
    /// It waits for tomorrow: there were enough today, from this device, this person or in this Aktion.
    Enough,
    /// It waits: signed out in the meantime, or the server is in trouble.
    Later,
    /// The server will never take it.
    Refused,
    /// Neither sent nor kept: only the person still has the text.
    Lost,
}

impl Became {
    fn waits(self) -> bool {
        matches!(self, Became::Offline | Became::Enough | Became::Later)
    }
}

/// What the answer to a Meldung means (`None`: there was none).
fn became(status: Option<u16>) -> Became {
    match status {
        Some(200..=299) => Became::Sent,
        None => Became::Offline,
        Some(429) => Became::Enough,
        Some(401 | 408 | 500..) => Became::Later,
        Some(_) => Became::Refused,
    }
}

fn prefix(person: &str) -> String {
    format!("meldung/{person}/")
}

thread_local! {
    /// Being sent now: the same one is not sent twice at once.
    static UNDERWAY: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

async fn waiting(person: &str) -> Vec<String> {
    if !supported() {
        return Vec::new();
    }
    let found = keys(&prefix(person)).await.map(|v| js_sys::Array::from(&v)).unwrap_or_default();
    found.iter().filter_map(|k| k.as_string()).collect()
}

/// How many Meldungen of `person` the server does not have yet.
pub async fn unsent(person: &str) -> usize {
    waiting(person).await.len()
}

async fn post(body: String) -> Became {
    became(net::call("POST", "/v6/meldungen", Some(body.into_bytes()), true).await.ok().map(|(status, _)| status))
}

/// Report: keep it, then send it.
pub async fn report(person: &str, meldung: &Meldung) -> Became {
    let Ok(body) = serde_json::to_string(meldung) else { return Became::Lost };
    let key = format!("{}{}", prefix(person), meldung.id);
    let kept = supported() && waiting(person).await.len() < PER_DEVICE as usize && put(&key, &body).await.is_ok();
    if kept {
        return send(&key, body).await.unwrap_or(Became::Later);
    }
    let became = post(body).await;
    if became.waits() {
        Became::Lost
    } else {
        became
    }
}

/// Send one that is kept under `key`, and let go of it when nothing more can come of it. `None`: it is being sent already.
async fn send(key: &str, body: String) -> Option<Became> {
    if !UNDERWAY.with(|u| u.borrow_mut().insert(key.to_string())) {
        return None;
    }
    let became = post(body).await;
    if !became.waits() {
        let _ = remove(key).await;
    }
    UNDERWAY.with(|u| u.borrow_mut().remove(key));
    Some(became)
}

/// The server can be reached: send what waits. An Aktion that had enough today does not hold up the others. One the server will never
/// take is gone, and the person hears of it.
pub async fn send_waiting(core: Core, person: &str) {
    let (mut refused, mut full) = (0usize, HashSet::new());
    for key in waiting(person).await {
        // (none: sent by another tab)
        let Some(body) = get(&key).await.ok().and_then(|v| v.as_string()) else { continue };
        let aktion = serde_json::from_str::<Meldung>(&body).map(|m| m.aktion_id).unwrap_or_default();
        if full.contains(&aktion) {
            continue;
        }
        match send(&key, body).await {
            Some(Became::Enough) => {
                full.insert(aktion);
            }
            Some(Became::Offline) => break,
            Some(Became::Refused) => refused += 1,
            // (one the server stumbles over does not hold up the others either)
            None | Some(Became::Later | Became::Sent | Became::Lost) => {}
        }
    }
    if refused > 0 {
        fm_diag::emit(fm_diag::Level::Warn, "net", Some("meldung.refused"), "Wartende Meldung abgelehnt", &[("count", refused.into())]);
        core.say(&crate::text::t().meldung_spaet_abgelehnt(refused));
    }
}

/// A Meldung as who manages the Aktion reads it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Reported {
    pub id: String,
    pub at: u64,
    pub written_at: u64,
    pub art: Art,
    pub text: String,
    pub version: String,
    pub geraet: String,
    pub done_at: Option<u64>,
    pub bereich: Option<Bereich>,
    pub schwer: bool,
}

/// One with all that came with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    pub meldung: Reported,
    pub log: Option<String>,
    /// A JPEG in base64.
    pub bild: Option<String>,
}

/// Which Meldungen are asked for; `None` is all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub art: Option<Art>,
    pub bereich: Option<Bereich>,
}

impl Filter {
    fn query(self) -> String {
        let art = self.art.map(|a| match a {
            Art::Fehler => "&art=fehler",
            Art::Idee => "&art=idee",
        });
        let bereich = self.bereich.map(|b| format!("&bereich={}", b.key())).unwrap_or_default();
        format!("{}{bereich}", art.unwrap_or_default())
    }
}

/// Why nothing came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Not {
    Reached,
    There,
}

async fn ask(method: &str, path: &str, body: Option<Value>) -> Result<Value, Not> {
    match net::json(method, path, body).await {
        Ok((200, v)) => Ok(v),
        Ok((404, _)) => Err(Not::There),
        _ => Err(Not::Reached),
    }
}

/// The Meldungen of an Aktion that `filter` lets through, the serious open ones first, then the open, then the done, from `before` on (what the page before said), and where the next page begins.
pub async fn page(aktion: &str, filter: Filter, before: Option<&str>) -> Result<(Vec<Reported>, Option<String>), Not> {
    let more = before.map(|b| format!("&before={b}")).unwrap_or_default();
    let v = ask("GET", &format!("/v6/meldungen?aktion={aktion}{}{more}", filter.query()), None).await?;
    let list = serde_json::from_value(v["meldungen"].clone()).map_err(|_| Not::Reached)?;
    Ok((list, v["next"].as_str().map(Into::into)))
}

/// One Meldung with its log and its picture.
pub async fn one(id: &str) -> Result<Whole, Not> {
    let v = ask("GET", &format!("/v6/meldungen/{id}"), None).await?;
    let meldung = serde_json::from_value(v["meldung"].clone()).map_err(|_| Not::Reached)?;
    let text = |key: &str| v[key].as_str().map(Into::into);
    Ok(Whole { meldung, log: text("log"), bild: text("bild") })
}

/// Tick it off, or open it again.
pub async fn set_done(id: &str, done: bool) -> Result<Reported, Not> {
    let v = ask("PATCH", &format!("/v6/meldungen/{id}"), Some(json!({ "done": done }))).await?;
    serde_json::from_value(v["meldung"].clone()).map_err(|_| Not::Reached)
}

/// Take what waits of `person` off the device.
pub async fn forget(person: &str) -> Result<(), ()> {
    if supported() {
        remove_prefix(&prefix(person)).await.map_err(|_| ())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meldung_waits_while_it_can_still_arrive() {
        assert_eq!(became(None), Became::Offline);
        assert_eq!(became(Some(429)), Became::Enough);
        for status in [401, 408, 500, 503] {
            assert_eq!(became(Some(status)), Became::Later, "{status}");
        }
        assert!(Became::Offline.waits() && Became::Enough.waits() && Became::Later.waits());
        assert_eq!(became(Some(201)), Became::Sent);
        for status in [400, 403, 404, 409, 413] {
            assert_eq!(became(Some(status)), Became::Refused, "{status}");
        }
        assert!(!Became::Sent.waits() && !Became::Refused.waits());
    }

    #[test]
    fn it_is_written_as_the_server_reads_it() {
        let m = Meldung {
            id: "m-1".into(),
            aktion_id: "a".into(),
            art: Art::Idee,
            text: "Größer".into(),
            version: "Version 1".into(),
            geraet: "Firefox".into(),
            written_at: 7,
            log: None,
            bereich: Some(Bereich::Abgleich),
            schwer: false,
            bild: None,
        };
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["art"], "idee");
        assert!(v["log"].is_null(), "none, not empty");
        assert_eq!(v["bereich"], "abgleich");
        let mut old = v;
        old.as_object_mut().unwrap().retain(|k, _| k != "bereich" && k != "schwer");
        assert_eq!(serde_json::from_value::<Meldung>(old).unwrap().aktion_id, "a", "one that waited through an update still goes");
    }

    #[test]
    fn a_bereich_has_the_same_name_here_and_there() {
        assert_eq!(Bereich::ALL.map(|b| serde_json::to_value(b).unwrap()), BEREICHE.map(Value::from));
        assert_eq!(Bereich::ALL.map(Bereich::key), BEREICHE);
        assert_eq!(serde_json::from_value::<Bereich>(json!("wetter")).unwrap(), Bereich::Sonst);
        assert_eq!(Filter { art: Some(Art::Fehler), bereich: Some(Bereich::Lauf) }.query(), "&art=fehler&bereich=lauf");
    }
}
