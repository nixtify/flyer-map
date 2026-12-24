//! The person's own account: `/v6/me`.
use super::{text, Ctx};
use crate::akteur::Kick;
use crate::directory::audit::Event;
use crate::{
    auth::brake,
    directory::{
        audit, credentials, grants,
        persons::{self, clean_name},
    },
    error::{fail, Code, Done},
    kdf,
};
use fm_host::{db::Db, http::response::Response};
use serde_json::{json, Value};

pub const PASSWORD_MIN: usize = 10;
pub const PASSWORD_MAX: usize = 200;

pub fn check_password(password: &str) -> Done<()> {
    let n = password.chars().count();
    if (PASSWORD_MIN..=PASSWORD_MAX).contains(&n) {
        Ok(())
    } else {
        Err(fail(Code::InvalidRequest, format!("password needs {PASSWORD_MIN} to {PASSWORD_MAX} characters")))
    }
}

/// Everything the app shows about the person and what they may do. No secrets.
pub async fn me_json<D: Db>(c: &Ctx<'_, D>) -> Done<Value> {
    let me = c.me()?;
    let now = c.now();
    let rows = grants::live_rows(c.db, &me.person.id, now).await?;
    let grants: Vec<Value> = rows
        .iter()
        .filter_map(|r| {
            r.grant().map(|g| json!({ "id": r.id, "role": g.role.as_str(), "scope": g.scope, "not_after": g.not_after, "plus": g.plus, "minus": g.minus }))
        })
        .collect();
    let passkeys: Vec<Value> = credentials::passkeys_of(c.db, &me.person.id)
        .await?
        .iter()
        .map(|p| json!({ "id": p.id, "label": p.label, "created_at": p.created_at, "last_used_at": p.last_used_at }))
        .collect();
    let totp = credentials::totp_of(c.db, &me.person.id).await?.is_some_and(|t| t.confirmed_at.is_some());
    Ok(json!({
        "person": { "id": me.person.id, "kind": me.person.kind, "handle": me.person.handle, "display_name": me.person.display_name },
        "session": { "id": me.session.id, "via": me.session.via },
        "grants": grants,
        "credentials": {
            "password": credentials::password_hash(c.db, &me.person.id).await?.is_some_and(|h| kdf::usable(&h)),
            "passkeys": passkeys,
            "totp": totp,
            "recovery_codes_left": credentials::unused_recovery_codes(c.db, &me.person.id).await?,
        },
    }))
}

pub async fn me<D: Db>(c: &Ctx<'_, D>) -> Done {
    Ok(Response::json(200, &me_json(c).await?))
}

pub async fn update_me<D: Db>(c: &Ctx<'_, D>) -> Done {
    let me = c.me()?;
    let body = c.body(2_000)?;
    let name = clean_name(&text(&body, "display_name", 60)?, "");
    if name.is_empty() {
        return Err(fail(Code::InvalidRequest, "display_name empty"));
    }
    persons::rename(c.db, &me.person.id, &name).await?;
    audit::record(
        c.db,
        c.now(),
        &Event { actor: Some(&me.person.id), org: None, aktion: None, action: "person.rename", target: Some(&me.person.id), detail: None },
    )
    .await?;
    Ok(Response::json(200, &json!({ "display_name": name })))
}

/// `POST /v6/me/password`: change the password (the current one is required); all other devices are signed out.
pub async fn change_password<D: Db>(c: &Ctx<'_, D>) -> Done {
    let me = c.me()?;
    let body = c.body(2_000)?;
    let (current, new) = (text(&body, "current", PASSWORD_MAX)?, text(&body, "new", PASSWORD_MAX)?);
    check_password(&new)?;
    let keys = [brake::own("password-change", &me.person.id)];
    brake::check(c.db, c.env, &keys).await?;
    let stored = credentials::password_hash(c.db, &me.person.id).await?;
    let ok = match stored {
        Some(hash) => kdf::verify_password(c.env.kdf.as_ref(), &c.env.config, &current, &hash).await?,
        None => false,
    };
    if !ok {
        brake::failed(c.db, c.env, &keys).await?;
        return Err(fail(Code::InvalidCredentials, "current password wrong"));
    }
    brake::succeeded(c.db, c.env, &keys).await?;
    let hash = kdf::hash_password(c.env.kdf.as_ref(), &c.env.config, &new, &c.env.bytes::<16>()).await?;
    credentials::set_password(c.db, &me.person.id, &hash, c.now()).await?;
    let others = revoke_other_sessions(c, &me.person.id, &me.session.id).await?;
    super::akteur::kick_session(c, &me.access, &Kick::others(&me.person.id, &me.session.id)).await?;
    audit::record(
        c.db,
        c.now(),
        &Event {
            actor: Some(&me.person.id),
            org: None,
            aktion: None,
            action: "password.change",
            target: Some(&me.person.id),
            detail: Some(&format!("signed out {others} devices")),
        },
    )
    .await?;
    Ok(Response::json(200, &json!({ "signed_out_devices": others })))
}

async fn revoke_other_sessions<D: Db>(c: &Ctx<'_, D>, person_id: &str, keep: &str) -> Done<u64> {
    Ok(crate::directory::sessions::revoke_others(c.db, person_id, keep, c.now()).await?)
}
