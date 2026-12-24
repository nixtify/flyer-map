//! The first setup of a deployment (`fm_directory::api::setup`): is it still to be done, the secrets it needs, and doing it. The secrets are made
//! on this device; the server only ever hears the setup key from whoever sets it up, and Cloudflare its hash.
use super::net;
use fm_identity::token::{hash_token, hex, new_token};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Only this tab, and only until the setup is done: the person goes to Cloudflare and back, and a phone may load the page again meanwhile.
const MADE: &str = "fm-setup";
/// The names the server gives and Cloudflare is told.
const SEAL: &str = "SEAL_KEY";
const KEY_HASH: &str = "SETUP_KEY_SHA256";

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

/// The secrets made here, each only if the deployment lacked it: a setup key nobody entered at Cloudflare would open nothing. Without `Debug`,
/// so that they cannot end up in a log.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Secrets {
    seal_key: Option<String>,
    pub setup_key: Option<String>,
}

impl Secrets {
    /// Make what is missing and not made yet. `random`: 32 new bytes each time, `None` when there are none to be had.
    fn complete(&mut self, missing: &[String], mut random: impl FnMut() -> Option<[u8; 32]>) -> Option<()> {
        for (name, secret) in [(SEAL, &mut self.seal_key), (KEY_HASH, &mut self.setup_key)] {
            if secret.is_none() && missing.iter().any(|m| m == name) {
                *secret = Some(new_token(&random()?));
            }
        }
        Some(())
    }

    /// What to enter at Cloudflare under this name.
    pub fn value(&self, name: &str) -> Option<String> {
        match name {
            SEAL => self.seal_key.clone(),
            KEY_HASH => self.setup_key.as_deref().map(hash_token),
            _ => None,
        }
    }
}

fn kept() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
}

/// The secrets made in this tab before.
pub fn made() -> Secrets {
    kept().and_then(|s| s.get_item(MADE).ok().flatten()).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// The setup is over (done here, or found done): nothing of it stays on the device, however it ended.
pub fn forget() {
    if let Some(store) = kept() {
        let _ = store.remove_item(MADE);
    }
}

fn random() -> Option<[u8; 32]> {
    let mut bytes = [0u8; 32];
    web_sys::window()?.crypto().ok()?.get_random_values_with_u8_array(&mut bytes).ok()?;
    Some(bytes)
}

/// The secrets for what is missing: those made before, else new ones. `None` when the browser gives no good randomness.
pub fn secrets(missing: &[String]) -> Option<Secrets> {
    let mut all = made();
    all.complete(missing, random)?;
    if let (Some(store), Ok(text)) = (kept(), serde_json::to_string(&all)) {
        let _ = store.set_item(MADE, &text);
    }
    Some(all)
}

/// What the person entered.
pub struct Entered {
    pub key: String,
    pub organisation: String,
    pub aktion: String,
    pub handle: String,
    pub password: String,
}

/// Why it did not go through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    WrongKey,
    HandleTaken,
    /// The server found something wrong the form did not.
    Invalid,
    TooOften,
    AlreadySetUp,
    NoAnswer,
    /// It is set up, but a wrong password opened the new account: nobody should use this deployment.
    OpenDoor,
}

fn refused(code: &str) -> Refused {
    match code {
        "signup_closed" => Refused::WrongKey,
        "conflict" => Refused::HandleTaken,
        "invalid_request" => Refused::Invalid,
        "rate_limited" => Refused::TooOften,
        "already_set_up" => Refused::AlreadySetUp,
        _ => Refused::NoAnswer,
    }
}

/// Set it up; the device is signed in as the owner afterwards. The name is shown as it was typed; the server compares it in lower case.
pub async fn create(e: Entered) -> Result<(), Refused> {
    let body = json!({
        "name": e.organisation,
        "aktion": e.aktion,
        "owner": { "handle": e.handle, "display_name": e.handle, "password": e.password },
    });
    // a key is always plain base64url; anything else is wrong before it is sent (and may not be allowed in a header)
    if !e.key.is_ascii() {
        return Err(Refused::WrongKey);
    }
    match net::json_with("POST", "/v6/organisations", body, ("x-setup-key", &e.key)).await {
        Ok((201, _)) => forget(),
        Ok((_, v)) => return Err(refused(v["error"]["code"].as_str().unwrap_or(""))),
        Err(_) => return Err(Refused::NoAnswer),
    }
    // The door must open to the right password only. Whether the platform derives passwords as it should shows on an account that exists, and this
    // is the first one. No answer proves nothing either way: the setup is done, and every delivery asks the same again (scripts/fm-edge-live.sh).
    let wrong = format!("falsch-{}", hex(&crate::core::now().to_be_bytes()));
    match net::json("POST", "/v6/session/password", Some(json!({ "handle": e.handle, "password": wrong }))).await {
        Ok((200, _)) => Err(Refused::OpenDoor),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made_for(missing: &[&str]) -> Secrets {
        let (mut s, mut n) = (Secrets::default(), 0);
        let missing: Vec<String> = missing.iter().map(|m| m.to_string()).collect();
        let random = || {
            n += 1;
            Some([n; 32])
        };
        s.complete(&missing, random).unwrap();
        s
    }

    #[test]
    fn what_goes_to_cloudflare_is_not_the_setup_key() {
        let s = made_for(&[SEAL, KEY_HASH]);
        assert_eq!(fm_identity::b64::decode(&s.value(SEAL).unwrap()), Some(vec![1; 32]));
        assert_eq!(s.value(KEY_HASH), s.setup_key.as_deref().map(hash_token));
        assert_eq!(s.value("ORIGINS"), None);
    }

    #[test]
    fn a_setup_key_is_only_made_when_the_deployment_has_none() {
        assert!(made_for(&[SEAL]).setup_key.is_none());
        assert!(made_for(&[KEY_HASH]).value(SEAL).is_none());
    }

    #[test]
    fn what_was_made_before_stays() {
        let mut s = made_for(&[SEAL]);
        let before = s.value(SEAL);
        s.complete(&[SEAL.to_string(), KEY_HASH.to_string()], || Some([9; 32])).unwrap();
        assert_eq!(s.value(SEAL), before);
        assert!(s.setup_key.is_some());
    }
}
