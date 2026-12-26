//! The directory of the server (who someone is, which Aktionen they may enter, the people of an Aktion), in the app's terms. The answers of
//! the directory are read as they are; nothing about rights is decided here.
use super::{net, Core};
use fm_protocol::{Invite, Offer, People, PeopleAsk, Person};
use fm_rights::{AccessSet, Grant};
use serde::Deserialize;
use serde_json::{json, Value};

/// The person signed in on this device.
#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
pub struct Me {
    pub id: String,
    pub name: String,
    pub access: AccessSet,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
pub struct AktionRow {
    pub id: String,
    pub org_id: String,
    pub name: String,
}

/// The person as the directory tells them.
fn who(v: &Value) -> Me {
    let grants: Vec<Grant> = v["grants"].as_array().into_iter().flatten().filter_map(|g| serde_json::from_value(g.clone()).ok()).collect();
    let id = v["person"]["id"].as_str().unwrap_or_default().to_string();
    let name = v["person"]["display_name"].as_str().or(v["person"]["handle"].as_str()).unwrap_or_default().to_string();
    Me { id, name, access: AccessSet::new(grants) }
}

/// Is there a server, and who is signed in? `Err`: no server answers here (the app was opened from files: only the try-out works).
pub async fn me() -> Result<Option<Me>, ()> {
    match net::json("GET", "/v6/me", None).await {
        Ok((200, v)) => Ok(Some(who(&v))),
        Ok((401, _)) => Ok(None),
        _ => Err(()),
    }
}

/// The directory's reason in the app's words.
fn words(v: &Value) -> String {
    match v["error"]["code"].as_str().unwrap_or("") {
        "invalid_credentials" => "Name oder Passwort stimmen nicht.".into(),
        "second_factor_required" => "Dieses Konto braucht zusätzlich den Code aus der Authenticator-App.".into(),
        "invite_invalid" => "Diesen Code gibt es nicht, oder er ist abgelaufen.".into(),
        "rate_limited" | "too_many_attempts" => "Zu viele Versuche. Bitte warte kurz.".into(),
        "" | "unavailable" => "Der Server antwortet gerade nicht.".into(),
        other => format!("Das ging nicht ({other})."),
    }
}

pub async fn sign_in(handle: &str, password: &str) -> Result<(), String> {
    match net::json("POST", "/v6/session/password", Some(json!({ "handle": handle, "password": password, "label": "Flyer Map" }))).await {
        Ok((200, _)) => Ok(()),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

/// Where an invitation leads: the Aktion it is for (`None`: a whole Organisation), and its Lauf, with who the person is now.
pub struct Joined {
    pub me: Me,
    pub aktion: Option<AktionRow>,
    pub lauf: Option<fm_domain::LaufId>,
}

pub async fn redeem(code: &str, name: &str) -> Result<Joined, String> {
    match net::json("POST", "/v6/invites/redeem", Some(json!({ "code": code, "display_name": name }))).await {
        Ok((200, v)) => {
            Ok(Joined { me: who(&v["me"]), aktion: serde_json::from_value(v["aktion"].clone()).ok(), lauf: v["lauf"].as_str().map(fm_domain::LaufId::new) })
        }
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

pub async fn sign_out() {
    let _ = net::json("POST", "/v6/session/logout", Some(json!({}))).await;
}

pub async fn aktionen() -> Vec<AktionRow> {
    match net::json("GET", "/v6/aktionen", None).await {
        Ok((200, v)) => serde_json::from_value(v["aktionen"].clone()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A new Aktion in an Organisation (P3): for who may manage the Aktionen there; the directory decides.
pub async fn create_aktion(org: &str, name: &str) -> Result<AktionRow, String> {
    match net::json("POST", "/v6/aktionen", Some(json!({ "org_id": org, "name": name }))).await {
        Ok((201, v)) => serde_json::from_value(v["aktion"].clone()).map_err(|_| words(&Value::Null)),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

/// A new name for an Aktion (P3).
pub async fn rename_aktion(id: &str, name: &str) -> Result<(), String> {
    match net::json("PATCH", &format!("/v6/aktionen/{id}"), Some(json!({ "name": name }))).await {
        Ok((200, _)) => Ok(()),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

/// May this person manage the Aktionen of an Organisation, or this Aktion (owner, admin)? A hint for the screens; the directory decides.
pub fn may_manage(me_access: &fm_rights::AccessSet, org: &str, aktion: Option<&str>) -> bool {
    let org = fm_rights::OrgId::new(org);
    let resource = match aktion {
        Some(a) => fm_rights::Resource::aktion(&org, &fm_rights::AktionId::new(a)),
        None => fm_rights::Resource::organisation(&org),
    };
    fm_rights::decide(me_access, crate::core::now(), fm_rights::Action::ManageAktion, &resource).is_allowed()
}

/// An open invitation as the directory lists it, with its code where this device made it.
fn invite_of(row: &Value, code: impl FnOnce(&str) -> Option<String>) -> Option<Invite> {
    let id = row["id"].as_str()?.to_string();
    Some(Invite {
        code: code(&id).unwrap_or_default(),
        id,
        role: serde_json::from_value(row["role"].clone()).ok()?,
        scope: serde_json::from_value(row["scope"].clone()).ok()?,
        not_after: row["not_after"].as_u64().unwrap_or(0),
        by: row["created_by"].as_str().unwrap_or_default().into(),
        label: row["label"].as_str().filter(|l| *l != "Einladung").unwrap_or_default().into(),
    })
}

/// When an invitation got the code it has.
fn made_at(row: &Value) -> Option<u64> {
    row["created_at"].as_u64()
}

/// The directory shows a code once: it is kept on this device for the list.
fn keep_code(core: Core, row: &Value, code: String) {
    let Some(id) = row["id"].as_str().map(str::to_string) else { return };
    let made = made_at(row);
    core.with_remote(move |r| {
        r.codes.insert(id, (code, made));
    });
}

/// Make an invitation.
pub async fn invite(core: Core, offer: Offer) -> Result<Invite, String> {
    let Offer { role, scope, label, valid_days, max_uses } = offer;
    let body = json!({ "role": role, "scope": scope, "label": label, "valid_hours": valid_days * 24, "max_uses": max_uses });
    match net::json("POST", "/v6/invites", Some(body)).await {
        Ok((201, v)) => made(core, &v),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

/// The Abhol-Link of the Aktion. The directory keeps its code and shows it to everybody who may hand it on.
pub async fn abhollink(core: Core) -> Result<Invite, String> {
    let aktion = core.peek_remote(|r| r.aktion.clone()).ok_or_else(|| words(&Value::Null))?;
    match net::json("POST", &format!("/v6/aktionen/{aktion}/abhollink"), Some(json!({}))).await {
        Ok((200 | 201, v)) => made(core, &v["abhollink"]),
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

/// An invitation as the directory answers it, `{invite, code}`; its code is kept for the list.
fn made(core: Core, v: &Value) -> Result<Invite, String> {
    let code = v["code"].as_str().and_then(fm_protocol::normalize_code);
    let made = invite_of(&v["invite"], |_| code).filter(|i| !i.code.is_empty()).ok_or_else(|| words(&Value::Null))?;
    keep_code(core, &v["invite"], made.code.clone());
    refresh(core);
    Ok(made)
}

/// Load the people of the Aktion and the open invitations, and keep them for the screens.
pub fn refresh(core: Core) {
    wasm_bindgen_futures::spawn_local(load(core));
}

async fn load(core: Core) {
    let Some(aktion) = core.peek_remote(|r| r.aktion.clone()) else { return };
    // the people of an Aktion are listed for who may manage them; nobody else asks
    if !core.peek(|i| crate::app::rights::may_manage_people(&i.device, super::now())).unwrap_or(false) {
        return;
    }
    let people = net::json("GET", &format!("/v6/aktionen/{aktion}/people"), None).await;
    let invites = net::json("GET", &format!("/v6/invites?aktion={aktion}"), None).await;
    core.with_remote(move |r| {
        let mut list: Vec<Person> = Vec::new();
        r.grant_ids.clear();
        if let Ok((200, v)) = people {
            for row in v["people"].as_array().into_iter().flatten() {
                let person = row["person_id"].as_str().unwrap_or_default().to_string();
                let name = row["display_name"].as_str().unwrap_or_default().to_string();
                let grant: Option<Grant> = serde_json::from_value(row.clone()).ok();
                let at = match list.iter().position(|p| p.principal == person) {
                    Some(at) => at,
                    None => {
                        list.push(Person { principal: person.clone(), name, grants: Vec::new(), last_seen: row["last_seen_at"].as_u64() });
                        list.len() - 1
                    }
                };
                if let Some(g) = grant {
                    list[at].grants.push(g.clone());
                    let id = row["grant_id"].as_str().unwrap_or_default().to_string();
                    r.grant_ids.push((person.clone(), g, id));
                }
            }
        }
        let mut open: Vec<Invite> = Vec::new();
        if let Ok((200, v)) = invites {
            let rows = v["invites"].as_array().into_iter().flatten().filter(|i| i["revoked_at"].is_null());
            // (renewed on another device since: the code of here is worth nothing any more)
            let made_here = |row: &Value, id: &str| r.codes.get(id).filter(|(_, made)| *made == made_at(row)).map(|(code, _)| code.clone());
            open.extend(rows.filter_map(|row| invite_of(row, |id| made_here(row, id))));
        }
        r.people = Some(People { people: list, invites: open });
    });
}

/// Ask the directory to change something; the list is loaded again afterwards.
pub fn ask(core: Core, ask: PeopleAsk) {
    core.change_people(vec![ask], move |done| match done {
        Ok(()) => core.say_done("Erledigt"),
        Err(why) => core.say(&why),
    });
}

/// Change one thing.
async fn change(core: Core, ask: PeopleAsk) -> Result<(), String> {
    let answer = match ask {
        PeopleAsk::List => return Ok(()),
        PeopleAsk::Change { id, label, valid_days } => {
            let hours = valid_days.map(|d| d * 24);
            net::json("PATCH", &format!("/v6/invites/{id}"), Some(json!({ "label": label, "valid_hours": hours }))).await
        }
        PeopleAsk::Withdraw { id } => net::json("DELETE", &format!("/v6/invites/{id}"), None).await,
        PeopleAsk::Renew { id, valid_days, rejoin } => {
            let hours = valid_days.map(|d| d * 24);
            net::json("POST", &format!("/v6/invites/{id}/renew"), Some(json!({ "rejoin": rejoin, "valid_hours": hours }))).await
        }
        PeopleAsk::Revoke { principal, grant } => {
            let id = core.peek_remote(|r| r.grant_ids.iter().find(|(p, g, _)| *p == principal && *g == grant).map(|(_, _, id)| id.clone())).flatten();
            match id {
                Some(id) => net::json("DELETE", &format!("/v6/grants/{id}"), None).await,
                None => Ok((404, Value::Null)),
            }
        }
    };
    match answer {
        Ok((200 | 201, v)) => {
            // (a new code)
            if let Some(code) = v["code"].as_str().and_then(fm_protocol::normalize_code) {
                keep_code(core, &v["invite"], code);
            }
            Ok(())
        }
        Ok((_, v)) => Err(words(&v)),
        Err(_) => Err(words(&Value::Null)),
    }
}

impl Core {
    /// Change the people or invitations, one after the other until one is refused. `done` hears it once the list shows what became of it.
    pub fn change_people(self, asks: Vec<PeopleAsk>, done: impl FnOnce(Result<(), String>) + 'static) {
        if !self.is_remote() {
            let refused = |r| crate::text::t().allgemein_geht_nicht(crate::model::words::reason(&r));
            return done(asks.into_iter().try_for_each(|ask| self.people(ask).map(|_| ()).map_err(refused)));
        }
        wasm_bindgen_futures::spawn_local(async move {
            let mut answer = Ok(());
            for ask in asks {
                answer = change(self, ask).await;
                if answer.is_err() {
                    break;
                }
            }
            load(self).await;
            done(answer);
        });
    }
}

const LAST: &str = "fm7/last";

/// Remember the Aktion opened last on this device, and as whom: without network the app goes on there.
pub fn remember(aktion: &AktionRow, me: &Me) {
    if let Some(store) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = store.set_item(LAST, &json!({ "aktion": aktion, "me": me }).to_string());
    }
}

pub fn last() -> Option<(AktionRow, Me)> {
    let text = web_sys::window()?.local_storage().ok().flatten()?.get_item(LAST).ok().flatten()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    Some((serde_json::from_value(v["aktion"].clone()).ok()?, serde_json::from_value(v["me"].clone()).ok()?))
}

pub fn forget() {
    if let Some(store) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = store.remove_item(LAST);
    }
}
