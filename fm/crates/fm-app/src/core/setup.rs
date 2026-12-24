//! The first setup of a deployment (`fm_directory::api::setup`): is it still to be done, the secrets it needs, and doing it. The secrets are made
//! on this device; the server only ever hears the setup key from whoever sets it up, and Cloudflare its hash.
use super::net;
use crate::text::t;
use fm_identity::token::{hash_token, hex};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Only this tab, and only until the setup is done: the person goes to Cloudflare and back, and a phone may load the page again meanwhile.
const MADE: &str = "fm-setup";

/// What somebody who opens the app signed out can do.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Setup {
    pub open: bool,
    /// The names of the secrets the deployment still lacks.
    #[serde(default)]
    pub missing: Vec<String>,
}

/// `None`: no answer.
pub async fn ask() -> Option<Setup> {
    match net::json("GET", "/v6/setup", None).await {
        Ok((200, v)) => serde_json::from_value(v).ok(),
        _ => None,
    }
}

/// The two secrets, as they are made here. Without `Debug`, so that they cannot end up in a log.
#[derive(Clone, Serialize, Deserialize)]
pub struct Secrets {
    seal_key: String,
    pub setup_key: String,
}

impl Secrets {
    fn from_random(random: &[u8; 32], more: &[u8; 32]) -> Secrets {
        Secrets { seal_key: fm_identity::b64::encode(random), setup_key: fm_identity::b64::encode(more) }
    }

    /// What to enter at Cloudflare under this name.
    pub fn value(&self, name: &str) -> Option<String> {
        match name {
            "SEAL_KEY" => Some(self.seal_key.clone()),
            "SETUP_KEY_SHA256" => Some(hash_token(&self.setup_key)),
            _ => None,
        }
    }
}

fn kept() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
}

/// The secrets made in this tab before, if any.
pub fn made() -> Option<Secrets> {
    serde_json::from_str(&kept()?.get_item(MADE).ok().flatten()?).ok()
}

/// The secrets made before, else new ones. `None` when the browser gives no good randomness.
pub fn secrets() -> Option<Secrets> {
    if let Some(before) = made() {
        return Some(before);
    }
    let crypto = web_sys::window()?.crypto().ok()?;
    let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
    crypto.get_random_values_with_u8_array(&mut a).ok()?;
    crypto.get_random_values_with_u8_array(&mut b).ok()?;
    let new = Secrets::from_random(&a, &b);
    if let (Some(store), Ok(text)) = (kept(), serde_json::to_string(&new)) {
        let _ = store.set_item(MADE, &text);
    }
    Some(new)
}

fn words(answer: &Value) -> String {
    match answer["error"]["code"].as_str().unwrap_or("") {
        "signup_closed" => t().einrichten_schluessel_falsch(),
        "already_set_up" => t().einrichten_schon_fertig(),
        "invalid_request" => t().einrichten_angaben(),
        "rate_limited" => t().einrichten_zu_oft(),
        _ => t().einrichten_keine_antwort(),
    }
}

/// What the person entered.
pub struct Entered {
    pub key: String,
    pub organisation: String,
    pub aktion: String,
    pub handle: String,
    pub password: String,
}

/// Set it up; the device is signed in as the owner afterwards. The name is shown as it was typed; the server compares it in lower case.
pub async fn create(e: Entered) -> Result<(), String> {
    let body = json!({
        "name": e.organisation,
        "aktion": e.aktion,
        "owner": { "handle": e.handle, "display_name": e.handle, "password": e.password },
    });
    // a key is always plain base64url; anything else is wrong before it is sent (and may not be allowed in a header)
    if !e.key.is_ascii() {
        return Err(t().einrichten_schluessel_falsch());
    }
    match net::json_with("POST", "/v6/organisations", body, ("x-setup-key", &e.key)).await {
        Ok((201, _)) => {}
        Ok((_, v)) => return Err(words(&v)),
        Err(_) => return Err(words(&Value::Null)),
    }
    if let Some(store) = kept() {
        let _ = store.remove_item(MADE);
    }
    // The door must open to the right password only. Whether the platform derives passwords as it should shows on an account that exists, and this
    // is the first one.
    let wrong = format!("falsch-{}", hex(&crate::core::now().to_be_bytes()));
    match net::json("POST", "/v6/session/password", Some(json!({ "handle": e.handle, "password": wrong }))).await {
        Ok((200, _)) => Err(t().einrichten_tuer_offen()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_to_cloudflare_is_not_the_setup_key() {
        let s = Secrets::from_random(&[7; 32], &[8; 32]);
        assert_eq!(fm_identity::b64::decode(&s.value("SEAL_KEY").unwrap()), Some(vec![7; 32]));
        assert_eq!(s.value("SETUP_KEY_SHA256"), Some(hash_token(&s.setup_key)));
        assert_eq!(s.value("ORIGINS"), None);
    }
}
