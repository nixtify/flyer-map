//! Signing in with a password (and the second factor, if the person has one), and signing out.
use super::{accounts::me_json, opt_text, text, Ctx};
use crate::akteur::Kick;
use crate::directory::audit::Event;
use crate::{
    auth::{brake, caller::clearing_cookie, device, session},
    directory::{
        audit,
        credentials::{self, TotpRow},
        persons,
    },
    error::{fail, Code, Done},
    kdf, seal,
};
use fm_host::{db::Db, http::response::Response};
use fm_identity::{
    account::{clean_handle, PASSWORD_MAX},
    recovery, totp,
};
use serde_json::{json, Value};

/// A person who has just proved who they are: `me`, and what the browser is to keep (the session, and the mark of a known device).
pub struct SignedIn {
    me: Value,
    cookies: Vec<String>,
}

impl SignedIn {
    /// `body` with `me` added, and the cookies.
    pub fn respond(self, status: u16, mut body: Value) -> Response {
        body["me"] = self.me;
        let mut response = Response::json(status, &body);
        for cookie in &self.cookies {
            response.add_header("set-cookie", cookie);
        }
        response
    }
}

/// Opens the session, whichever way the person came in.
pub async fn open_session<D: Db>(c: &Ctx<'_, D>, person: persons::Person, via: &str, label: &str) -> Done<SignedIn> {
    let opening = session::new(c.env, &person.id, via, label);
    let event = Event { actor: Some(&person.id), org: None, aktion: None, action: "session.open", target: Some(&opening.session.id), detail: Some(via) };
    c.db.batch(&[opening.insert, audit::record_stmt(c.now(), &event)]).await?;
    session::opened(c.db, c.env).await;
    let cookies = [Some(opening.set_cookie), device::mark(c.env, &person.id)].into_iter().flatten().collect();
    Ok(SignedIn { me: me_json(c, &person, &opening.session).await?, cookies })
}

/// The second factor `row` of a person: a TOTP code (used once) or a recovery code.
pub async fn check_second_factor<D: Db>(c: &Ctx<'_, D>, person_id: &str, row: &TotpRow, totp_code: Option<&str>, recovery_code: Option<&str>) -> Done<bool> {
    let now = c.now();
    if let Some(code) = totp_code {
        let key = c.env.config.seal_key.as_deref().and_then(seal::key_from).ok_or_else(|| fail(Code::Internal, "seal key missing"))?;
        let secret = seal::open(&key, &row.secret_sealed).ok_or_else(|| fail(Code::Internal, "secret unreadable"))?;
        return match totp::verify(&secret, now, code, row.last_step) {
            Some(step) => Ok(credentials::use_totp_step(c.db, person_id, step).await?),
            None => Ok(false),
        };
    }
    if let Some(code) = recovery_code.and_then(recovery::normalize) {
        return Ok(credentials::use_recovery_code(c.db, person_id, &recovery::hash_code(&code), now).await?);
    }
    Ok(false)
}

/// `POST /v6/session/password` `{handle, password, totp?, recovery_code?, label?}`.
pub async fn password<D: Db>(c: &Ctx<'_, D>) -> Done {
    let body = c.body(2_000)?;
    let handle = clean_handle(&text(&body, "handle", 80)?).ok_or_else(|| fail(Code::InvalidCredentials, "sign-in failed"))?;
    let password = text(&body, "password", PASSWORD_MAX)?;
    let person = persons::by_handle(c.db, &handle).await?.filter(|p| p.disabled_at.is_none());
    let keys = brake::name(c.request, c.env, "sign-in", &handle, person.as_ref());
    let (totp_code, recovery_code) = (opt_text(&body, "totp", 12)?, opt_text(&body, "recovery_code", 30)?);
    let person = brake::guard(c.db, c.env, &keys, prove(c, person, &password, totp_code.as_deref(), recovery_code.as_deref())).await?;
    let label = opt_text(&body, "label", 60)?.unwrap_or_default();
    Ok(open_session(c, person, "password", &label).await?.respond(200, json!({})))
}

/// The person, if the password is theirs, and the second factor when they have one.
async fn prove<D: Db>(
    c: &Ctx<'_, D>,
    person: Option<persons::Person>,
    password: &str,
    totp_code: Option<&str>,
    recovery_code: Option<&str>,
) -> Done<persons::Person> {
    let wrong = || fail(Code::InvalidCredentials, "sign-in failed");
    let (stored, totp) = match &person {
        Some(p) => credentials::password_and_totp(c.db, &p.id).await?,
        None => (None, None),
    };
    let verified = match &stored {
        Some(hash) => kdf::verify_password(c.env.kdf.as_ref(), &c.env.config, password, hash).await?,
        None => {
            kdf::waste_time(c.env.kdf.as_ref(), &c.env.config, password).await?;
            false
        }
    };
    let person = person.filter(|_| verified).ok_or_else(wrong)?;
    if let Some(factor) = totp.filter(|t| t.confirmed_at.is_some()) {
        if totp_code.is_none() && recovery_code.is_none() {
            return Err(fail(Code::SecondFactorRequired, "enter the code of the authenticator app"));
        }
        if !check_second_factor(c, &person.id, &factor, totp_code, recovery_code).await? {
            return Err(wrong());
        }
    }
    Ok(person)
}

/// `POST /v6/session/logout`: ends this device's session and clears the cookie.
pub async fn logout<D: Db>(c: &Ctx<'_, D>) -> Done {
    if let Some(me) = c.caller.as_ref() {
        crate::directory::sessions::revoke(c.db, &me.person.id, &me.session.id, c.now()).await?;
        audit::record(
            c.db,
            c.now(),
            &Event { actor: Some(&me.person.id), org: None, aktion: None, action: "session.close", target: Some(&me.session.id), detail: None },
        )
        .await?;
        super::akteur::kick_session(c, &me.access, &Kick::session(&me.person.id, &me.session.id)).await?;
    }
    let mut response = Response::json(200, &json!({ "ok": true }));
    response.set_header("set-cookie", &clearing_cookie());
    Ok(response)
}
