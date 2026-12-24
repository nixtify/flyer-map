//! The first setup: the setup key makes one Organisation, once, and nobody without it makes any.
mod support;
use fm_directory::{directory, SCHEMA};
use fm_host::db::{sqlite::SqliteDb, stmt, Db};
use futures::executor::block_on;
use serde_json::{json, Value};
use support::*;

/// As it runs for the owner: sign-up is not open.
fn deployment(vars: &[(&str, &str)]) -> World {
    World::with(&[vars, &[("OPEN_SIGNUP", "")]].concat())
}

fn owner(handle: &str) -> Value {
    json!({ "name": "Verein", "owner": { "handle": handle, "password": "correct horse battery" } })
}

fn found(w: &World, body: Value, key: &str) -> Reply {
    w.call_with("POST", "/v6/organisations", Some(body), None, &[("x-setup-key", key)])
}

fn state(w: &World) -> Value {
    w.call("GET", "/v6/setup", None, None).json
}

fn count(w: &World, table: &str) -> u64 {
    let row = block_on(w.app.db.first(&stmt(format!("SELECT COUNT(*) AS n FROM {table}"), Vec::new()))).unwrap().unwrap();
    serde_json::to_value(row).unwrap()["n"].as_u64().unwrap()
}

#[test]
fn an_organisation_needs_the_setup_key() {
    let w = deployment(&[]);
    assert_eq!(w.post("/v6/organisations", owner("anna"), None).code(), "signup_closed");
    assert_eq!(found(&w, owner("anna"), "wrong").code(), "signup_closed");
    assert_eq!(state(&w), json!({ "open": true, "missing": [] }), "a refused try closes nothing");
    let ok = found(&w, owner("anna"), SETUP_KEY);
    assert_eq!(ok.status, 201);
    assert!(ok.cookie.as_deref().unwrap().starts_with("__Host-fm="));
    assert_eq!(ok.json["me"]["grants"][0]["role"], "owner");
    assert_eq!(ok.json["me"]["grants"][0]["scope"]["kind"], "organisation");
    assert_eq!(ok.json["aktion"], Value::Null, "the setup script asks for none");
}

#[test]
fn the_key_opens_the_door_once() {
    let w = deployment(&[]);
    assert_eq!(found(&w, owner("anna"), SETUP_KEY).status, 201);
    assert_eq!(state(&w), json!({ "open": false }), "and nothing is said about the secrets any more");
    let again = found(&w, owner("bernd"), SETUP_KEY);
    assert_eq!((again.status, again.code(), again.cookie.is_none()), (409, "already_set_up", true));
    // who does not have the key is not told more than before
    assert_eq!(found(&w, owner("bernd"), "wrong").code(), "signup_closed");
    assert_eq!((count(&w, "organisations"), count(&w, "persons")), (1, 1));
}

/// Two setups at the same moment: both find the door open, and both derive their password before either writes. The second leaves nothing.
#[test]
fn of_two_setups_at_once_one_leaves_nothing_behind() {
    let w = deployment(&[]);
    let key = [("x-setup-key", SETUP_KEY)];
    let (a, b) = block_on(futures::future::join(
        w.ask("POST", "/v6/organisations", Some(owner("anna")), None, &key),
        w.ask("POST", "/v6/organisations", Some(owner("bernd")), None, &key),
    ));
    assert_eq!((a.status, b.status, b.code()), (201, 409, "already_set_up"));
    assert_eq!((count(&w, "organisations"), count(&w, "persons"), count(&w, "einrichtung")), (1, 1, 1));
}

/// Going back to a Worker from before this table and setting up there: no row, but an Organisation. The key stays used, the app asks to sign in.
#[test]
fn an_organisation_an_older_worker_made_counts() {
    let w = deployment(&[("SETUP_KEY_SHA256", "")]);
    block_on(w.app.db.batch(&[directory::aktionen::insert_organisation_stmt("o_old", "Verein", 1)])).unwrap();
    assert_eq!(state(&w), json!({ "open": false }));
    let w = deployment(&[]);
    block_on(w.app.db.batch(&[directory::aktionen::insert_organisation_stmt("o_old", "Verein", 1)])).unwrap();
    assert_eq!(found(&w, owner("anna"), SETUP_KEY).code(), "already_set_up");
}

#[test]
fn the_first_aktion_comes_with_the_setup() {
    let w = deployment(&[]);
    let mut body = owner("anna");
    body["aktion"] = json!("Frühjahr");
    let made = found(&w, body, SETUP_KEY);
    assert_eq!(made.status, 201, "{:?}", made.json);
    let cookie = made.cookie.unwrap();
    let list = w.get("/v6/aktionen", &cookie).json["aktionen"].clone();
    assert_eq!((list[0]["name"].as_str(), list[0]["id"].as_str()), (Some("Frühjahr"), made.json["aktion"]["id"].as_str()));
    let log = w.get(&format!("/v6/audit?org={}", made.json["organisation"]["id"].as_str().unwrap()), &cookie);
    let actions: Vec<_> = log.json["entries"].as_array().unwrap().iter().filter_map(|e| e["action"].as_str()).collect();
    assert!(actions.contains(&"organisation.create") && actions.contains(&"aktion.create"), "{actions:?}");
}

#[test]
fn a_setup_that_fails_leaves_the_door_open() {
    let w = deployment(&[]);
    let go = |owner: Value, name: &str| found(&w, json!({ "name": name, "owner": owner }), SETUP_KEY);
    let good = json!({ "handle": "anna", "password": "correct horse battery" });
    assert_eq!(go(json!({ "handle": "anna", "password": "short" }), "V").code(), "invalid_request");
    assert_eq!(go(json!({ "handle": "a b", "password": "correct horse battery" }), "V").code(), "invalid_request");
    assert_eq!(go(json!({ "password": "correct horse battery" }), "V").code(), "invalid_request");
    assert_eq!(go(good.clone(), "").code(), "invalid_request");
    let long = found(&w, json!({ "name": "V", "aktion": "x".repeat(81), "owner": good }), SETUP_KEY);
    assert_eq!(long.code(), "invalid_request");
    assert_eq!(found(&w, json!([1]), SETUP_KEY).code(), "invalid_request");
    let no_json = w.call_with("POST", "/v6/organisations", None, None, &[("x-setup-key", SETUP_KEY)]);
    assert_eq!(no_json.code(), "unsupported_media_type");
    w.kdf_refuses.set(true);
    assert_eq!(found(&w, owner("anna"), SETUP_KEY).status, 503);
    w.kdf_refuses.set(false);
    assert_eq!(state(&w), json!({ "open": true, "missing": [] }));
    assert_eq!(found(&w, owner("anna"), SETUP_KEY).status, 201);
}

#[test]
fn the_app_hears_which_secrets_are_missing() {
    let missing = |vars: &[(&str, &str)]| state(&deployment(vars))["missing"].clone();
    assert_eq!(missing(&[("SETUP_KEY_SHA256", "")]), json!(["SETUP_KEY_SHA256"]));
    assert_eq!(missing(&[("SEAL_KEY", ""), ("SETUP_KEY_SHA256", "")]), json!(["SEAL_KEY", "SETUP_KEY_SHA256"]));
    // the key itself pasted where its hash belongs, and a seal key that is cut short: there, and of no use
    assert_eq!(missing(&[("SETUP_KEY_SHA256", SETUP_KEY), ("SEAL_KEY", "abc")]), json!(["SEAL_KEY", "SETUP_KEY_SHA256"]));
    // and without a key on the server no key opens
    let none = deployment(&[("SETUP_KEY_SHA256", "")]);
    assert_eq!(found(&none, owner("anna"), "").code(), "signup_closed");
}

#[test]
fn guessing_the_key_is_slowed_down() {
    let w = deployment(&[]);
    for _ in 0..8 {
        assert_eq!(found(&w, owner("anna"), "wrong").code(), "signup_closed");
    }
    assert_eq!(found(&w, owner("anna"), SETUP_KEY).code(), "rate_limited");
}

#[test]
fn open_sign_up_makes_any_number_but_takes_no_wrong_key() {
    let w = World::new();
    assert_eq!(found(&w, owner("anna"), "wrong").code(), "signup_closed");
    assert_eq!(w.post("/v6/organisations", owner("anna"), None).status, 201);
    assert_eq!(state(&w)["open"], false);
    assert_eq!(w.post("/v6/organisations", owner("bernd"), None).status, 201);
    assert_eq!(found(&w, owner("carla"), SETUP_KEY).status, 201);
    assert_eq!(w.post("/v6/organisations", owner("anna"), None).code(), "conflict", "handle taken");
}

/// The migration on a deployment that is in use already: it counts as set up.
#[test]
fn a_deployment_with_an_organisation_is_set_up() {
    let db = SqliteDb::in_memory().unwrap();
    let (before, einrichtung) = SCHEMA.split_once("-- The first setup:").unwrap();
    let einrichtung = format!("--{einrichtung}");
    let run = |sql: &str| {
        let code: String = sql.lines().filter(|l| !l.trim_start().starts_with("--")).collect::<Vec<_>>().join("\n");
        let all: Vec<_> = code.split(';').filter(|s| !s.trim().is_empty()).map(|s| stmt(s, Vec::new())).collect();
        block_on(db.batch(&all)).unwrap();
    };
    run(before);
    run("INSERT INTO organisations (id, name, created_at) VALUES ('o1', 'Verein', 1), ('o2', 'Zweiter', 2)");
    run(&einrichtung);
    assert!(block_on(directory::einrichtung::done(&db)).unwrap());
}

/// Open sign-up is for the flows on this machine only: neither the configuration that ships nor the script that ships it may ask for it.
#[test]
fn what_ships_does_not_open_sign_up() {
    for shipped in [include_str!("../../fm-edge/wrangler.toml"), include_str!("../../../../scripts/fm-edge-deploy.sh")] {
        assert!(!shipped.contains("OPEN_SIGNUP"));
    }
}
