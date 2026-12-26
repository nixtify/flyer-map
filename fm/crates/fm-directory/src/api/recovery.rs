//! Recovery codes: making new ones, and signing in with one when every device and passkey is gone.
use super::{
    opt_text,
    second_factor::{self, new_recovery_codes},
    text, Ctx,
};
use crate::directory::audit::Event;
use crate::{
    auth::brake,
    directory::{audit, credentials, persons},
    error::{fail, Code, Done},
};
use fm_host::{db::Db, http::response::Response};
use fm_identity::{account::clean_handle, recovery};
use serde_json::json;

/// `POST /v6/recovery-codes` `{code?}`: replaces the codes. Shown once. They stand in for the second factor, so whoever has one shows it first.
pub async fn generate<D: Db>(c: &Ctx<'_, D>) -> Done {
    second_factor::shown(c, opt_text(&c.body(500)?, "code", 30)?.as_deref()).await?;
    Ok(Response::json(200, &json!({ "recovery_codes": new_recovery_codes(c).await? })))
}

/// `POST /v6/session/recovery` `{handle, code, label?}`: signs in with one recovery code (used up). The app then asks for a new way to sign in.
pub async fn sign_in<D: Db>(c: &Ctx<'_, D>) -> Done {
    let body = c.body(1_000)?;
    let handle = clean_handle(&text(&body, "handle", 80)?).ok_or_else(|| fail(Code::InvalidCredentials, "sign-in failed"))?;
    let person = persons::by_handle(c.db, &handle).await?.filter(|p| p.disabled_at.is_none());
    let keys = brake::name(c.request, c.env, "recovery", &handle, person.as_ref());
    let normalized = recovery::normalize(&text(&body, "code", 30)?);
    let person = brake::guard(c.db, c.env, &keys, async {
        let used = match (&person, &normalized) {
            (Some(p), Some(code)) => credentials::use_recovery_code(c.db, &p.id, &recovery::hash_code(code), c.now()).await?,
            _ => false,
        };
        person.filter(|_| used).ok_or_else(|| fail(Code::InvalidCredentials, "sign-in failed"))
    })
    .await?;
    audit::record(c.db, c.now(), &Event { actor: Some(&person.id), org: None, aktion: None, action: "recovery.use", target: Some(&person.id), detail: None })
        .await?;
    let label = opt_text(&body, "label", 60)?.unwrap_or_default();
    Ok(super::sign_in::open_session(c, person, "recovery", &label).await?.respond(200, json!({})))
}
