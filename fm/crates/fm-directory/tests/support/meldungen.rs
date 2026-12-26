//! What the tests of the Meldungen share.
use super::{Reply, World};
use fm_directory::directory::meldungen::MeldungRow;
use serde_json::{json, Value};

pub fn report(id: &str, aktion: &str) -> Value {
    json!({ "id": id, "aktion_id": aktion, "art": "fehler", "text": "Nordstadt geht nicht auf", "version": "Version 41", "geraet": "Safari 18, iOS", "log": "{\"events\":[]}" })
}

pub fn with(mut body: Value, key: &str, value: Value) -> Value {
    body[key] = value;
    body
}

pub fn list(w: &World, cookie: &str, aktion: &str) -> Reply {
    w.get(&format!("/v6/meldungen?aktion={aktion}"), cookie)
}

pub fn row(id: String, aktion: &str, at: u64) -> MeldungRow {
    let (art, text, version, geraet) = ("idee".into(), "x".into(), "v".into(), "g".into());
    MeldungRow { id, aktion_id: aktion.into(), at, written_at: 0, art, text, version, geraet, done_at: None, bereich: None, schwer: false, rang: 0 }
}

pub fn ids(page: &Value) -> Vec<String> {
    page["meldungen"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_string()).collect()
}
