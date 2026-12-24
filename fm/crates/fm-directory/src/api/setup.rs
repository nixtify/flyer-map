//! The first setup: whether it is still to be done (`GET /v6/setup`), and doing it (`POST /v6/organisations`): the Organisation, its owner and,
//! if wanted, the first Aktion. The owner proves with the setup key that the deployment is theirs. The key opens this door once.
use super::{opt_text, text, Ctx};
use crate::{
    auth::brake,
    directory::{
        aktionen::{self, AktionRow},
        audit::{self, Event},
        credentials, einrichtung, grants,
        persons::{self, clean_name, Person},
    },
    error::{fail, Code, Done},
    kdf, seal,
};
use fm_host::{db::Db, http::response::Response};
use fm_identity::{
    account::{clean_handle, PASSWORD_MAX},
    token::{constant_time_eq, hash_token},
    Grant, OrgId, Role, Scope,
};
use serde_json::{json, Value};

/// `GET /v6/setup`: is there no Organisation yet, and which secrets of the deployment are missing or unusable for making one (names only)?
/// Asked by whoever opens the app signed out. Once it is set up, nothing more is said.
pub async fn state<D: Db>(c: &Ctx<'_, D>) -> Done {
    if einrichtung::done(c.db).await? {
        return Ok(Response::json(200, &json!({ "open": false })));
    }
    let config = &c.env.config;
    let key = config.setup_key_sha256.as_deref().is_some_and(|k| k.len() == 64 && k.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    let seal = config.seal_key.as_deref().and_then(seal::key_from).is_some();
    let missing: Vec<&str> = [("SEAL_KEY", seal), ("SETUP_KEY_SHA256", key)].into_iter().filter(|(_, there)| !there).map(|(name, _)| name).collect();
    Ok(Response::json(200, &json!({ "open": true, "missing": missing })))
}

/// May the caller make an Organisation? A key that is given must be the right one; without a key only where sign-up is open.
fn let_in<D: Db>(c: &Ctx<'_, D>) -> bool {
    match (c.request.header("x-setup-key"), &c.env.config.setup_key_sha256) {
        (Some(given), Some(want)) => constant_time_eq(want.as_bytes(), hash_token(given).as_bytes()),
        (Some(_), None) => false,
        (None, _) => c.env.config.open_signup,
    }
}

/// `POST /v6/organisations` `{name, aktion?, owner: {handle, password, display_name?}}`, with the setup key in `x-setup-key`.
pub async fn create_organisation<D: Db>(c: &Ctx<'_, D>) -> Done {
    let keys = [brake::place(c.request, "signup", brake::SETUP)];
    brake::check(c.db, c.env, &keys).await?;
    if !let_in(c) {
        brake::failed(c.db, c.env, &keys).await?;
        return Err(fail(Code::SignupClosed, "organisations are created with the setup key"));
    }
    let only_one = !c.env.config.open_signup;
    let set_up = || fail(Code::AlreadySetUp, "the setup key has been used");
    if only_one && einrichtung::done(c.db).await? {
        return Err(set_up());
    }
    let body = c.body(5_000)?;
    let name = text(&body, "name", 80)?;
    let aktion_name = opt_text(&body, "aktion", 80)?;
    let owner = body.get("owner").and_then(Value::as_object).ok_or_else(|| fail(Code::InvalidRequest, "owner missing"))?;
    let handle = clean_handle(&text(owner, "handle", 80)?).ok_or_else(|| fail(Code::InvalidRequest, "handle: 3 to 40 letters, digits, . _ - @ +"))?;
    let display = clean_name(&opt_text(owner, "display_name", 60)?.unwrap_or_default(), &handle);
    let password = text(owner, "password", PASSWORD_MAX)?;
    super::accounts::check_password(&password)?;

    let now = c.now();
    let (org_id, person_id) = (c.env.id("o"), c.env.id("p"));
    let person = Person { id: person_id.clone(), kind: "person".into(), handle: Some(handle), display_name: display, created_at: now, disabled_at: None };
    let hash = kdf::hash_password(c.env.kdf.as_ref(), &c.env.config, &password, &c.env.bytes::<16>()).await?;
    let grant = Grant::new(Role::Owner, Scope::Organisation { org: OrgId::new(&org_id) });
    let aktion = aktion_name.map(|name| AktionRow {
        id: c.env.id("a"),
        org_id: org_id.clone(),
        name,
        created_by: person_id.clone(),
        created_at: now,
        archived_at: None,
    });
    let event = |aktion, action, target| Event { actor: Some(&person_id), org: Some(&org_id), aktion, action, target, detail: None };
    let mut batch = vec![
        aktionen::insert_organisation_stmt(&org_id, &name, now),
        // all or nothing: of two setups at the same moment the second fails here, whatever `done` said above
        einrichtung::mark_stmt(&org_id, now, only_one),
        persons::insert_stmt(&person),
        credentials::set_password_stmt(&person_id, &hash, now),
        grants::insert_stmt(&c.env.id("g"), &person_id, &grant, None, None, now),
        audit::record_stmt(now, &event(None, "organisation.create", Some(&org_id))),
    ];
    if let Some(row) = &aktion {
        batch.push(aktionen::insert_stmt(row));
        batch.push(audit::record_stmt(now, &event(Some(&row.id), "aktion.create", Some(&row.id))));
    }
    if let Err(e) = c.db.batch(&batch).await {
        return Err(match e {
            e if einrichtung::is_taken(&e) => set_up(),
            e if persons::is_unique_violation(&e) => fail(Code::Conflict, "handle taken"),
            e => e.into(),
        });
    }
    brake::succeeded(c.db, c.env, &keys).await?;
    let signed_in = super::sign_in::open_session(c, person, "setup", "Gerät").await?;
    Ok(signed_in.respond(201, json!({ "organisation": { "id": org_id, "name": name }, "aktion": aktion })))
}
