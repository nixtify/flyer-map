//! Invitations: handing them out, listing and withdrawing them, and redeeming one (the way guests and new members come in).
use super::{akteur, opt_capabilities, opt_int, opt_text, Ctx, Json};
use crate::directory::audit::Event;
use crate::{
    akteur::Akteure,
    auth::{brake, caller::access_of, session, Caller},
    directory::{
        aktionen, audit,
        grants::{self, names},
        invites::{self, InviteRow},
        persons::{self, clean_name, Person},
        sessions::Session,
    },
    error::{fail, Code, Done},
};
use fm_host::{db::Db, http::response::Response, params};
use fm_identity::{hand_out, invite, AccessSet, Action, Denial, Grant, Resource, Role, Scope};
use serde_json::{json, Value};

pub(super) fn public(row: &InviteRow) -> Value {
    json!({
        "id": row.id, "role": row.role, "scope": row.invite().map(|i| i.scope), "label": row.label, "max_uses": row.max_uses, "uses": row.uses,
        "not_after": row.not_after, "grant_ttl_ms": row.grant_ttl_ms, "created_by": row.created_by, "created_at": row.created_at, "revoked_at": row.revoked_at,
        "plus": row.invite().map(|i| i.plus), "minus": row.invite().map(|i| i.minus), "abhollink": row.code_sealed.is_some(),
    })
}

pub(super) fn refusal(d: Denial) -> crate::error::Failure {
    match d {
        Denial::RoleScopeMismatch => fail(Code::InvalidRequest, "this role does not fit that place"),
        Denial::OutOfScope | Denial::NoGrant | Denial::Expired => fail(Code::NotFound, "not found"),
        Denial::WrongAufgabe | Denial::MissingCapability | Denial::CannotHandOut => fail(Code::Forbidden, "not allowed"),
    }
}

/// The grant as `giver` may hand it out now. Guests of a Lauf are let in by whoever may start Läufe there, which the Akteur knows.
pub(super) async fn handed_out<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, giver: (&str, &AccessSet), wanted: Grant) -> Done<Grant> {
    let Scope::Lauf { org, aktion, lauf } = &wanted.scope else { return hand_out(giver.1, c.now(), wanted).map_err(refusal) };
    if !wanted.is_sound() || !wanted.plus.is_empty() {
        return Err(refusal(Denial::RoleScopeMismatch));
    }
    let mut given = akteur::guest(c, akteure, giver, (&org.0, &aktion.0, lauf)).await?;
    given.minus.extend(&wanted.minus);
    given.minus.sort_unstable();
    given.minus.dedup();
    given.not_after = given.not_after.into_iter().chain(wanted.not_after).min();
    Ok(given)
}

/// What an invitation without a name of its own is called.
const UNNAMED: &str = "Einladung";

/// The name the body gives an invitation. An empty one is an answer too: it has none. `None`: nothing is said of it.
fn label_in(body: &Json) -> Done<Option<String>> {
    if body.get("label").and_then(Value::as_str).is_some_and(|l| l.trim().is_empty()) {
        return Ok(Some(UNNAMED.into()));
    }
    Ok(opt_text(body, "label", 60)?.map(|l| clean_name(&l, UNNAMED)))
}

/// `POST /v6/invites` `{role, scope, plus?, minus?, label?, max_uses?, valid_hours?, grant_hours?}`. The code is in the answer, once.
pub async fn create<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A) -> Done {
    let me = c.me()?;
    let body = c.body(5_000)?;
    let role = body.get("role").and_then(Value::as_str).and_then(Role::parse).ok_or_else(|| fail(Code::InvalidRequest, "role unknown"))?;
    let scope: Scope = serde_json::from_value(body.get("scope").cloned().unwrap_or(Value::Null)).map_err(|_| fail(Code::InvalidRequest, "scope malformed"))?;
    let grant = Grant {
        plus: opt_capabilities(&body, "plus")?.unwrap_or_default(),
        minus: opt_capabilities(&body, "minus")?.unwrap_or_default(),
        ..Grant::new(role, scope.clone())
    };
    let ttl_ms = opt_int(&body, "grant_hours", 1, 24 * 365)?.map(|h| h * 3_600_000);
    if !(Grant { not_after: ttl_ms, ..grant.clone() }).is_sound() {
        return Err(refusal(Denial::RoleScopeMismatch));
    }
    let grant = handed_out(c, akteure, (&me.person.id, &me.access), grant).await?;
    if let Some(aktion) = scope.aktion() {
        if aktionen::get(c.db, &aktion.0).await?.is_none_or(|a| a.org_id != scope.org().0) {
            return Err(fail(Code::NotFound, "aktion not found"));
        }
    }
    let now = c.now();
    let max_uses = opt_int(&body, "max_uses", 1, 100_000)?.map_or(1, |n| n as u32);
    let valid_ms = opt_int(&body, "valid_hours", 1, 24 * 365)?.unwrap_or(72) * 3_600_000;
    let code = invite::new_code(&c.env.bytes::<{ invite::CODE_LEN }>());
    let label = label_in(&body)?.unwrap_or_else(|| UNNAMED.into());
    let row = InviteRow { grant_ttl_ms: ttl_ms, ..new_row(c, me, &grant, &code, label, max_uses, now + valid_ms) };
    c.db.batch(&[invites::insert_stmt(&row), audit::record_stmt(now, &made(me, &row))]).await?;
    Ok(Response::json(201, &json!({ "invite": public(&row), "code": invite::display(&code), "link": format!("/beitreten/{code}") })))
}

/// A new invitation to `grant`, not stored yet.
pub(super) fn new_row<D: Db>(c: &Ctx<'_, D>, me: &Caller, grant: &Grant, code: &str, label: String, max_uses: u32, not_after: u64) -> InviteRow {
    let columns = grant.scope.columns();
    InviteRow {
        id: c.env.id("i"),
        code_hash: invite::hash_code(code),
        role: grant.role.as_str().into(),
        scope_kind: columns.kind.into(),
        org_id: columns.org,
        aktion_id: columns.aktion,
        gruppe_id: columns.gruppe,
        gebiet_id: columns.gebiet,
        max_uses: Some(max_uses),
        uses: 0,
        not_after: Some(not_after),
        grant_ttl_ms: None,
        label,
        created_by: me.person.id.clone(),
        created_at: c.now(),
        revoked_at: None,
        plus: names(&grant.plus),
        minus: names(&grant.minus),
        lauf_id: columns.lauf,
        code_sealed: None,
    }
}

/// [`handed_out`] for a link that outlives the day and is everybody's: a right that ends does not hand it out.
pub(super) async fn handed_out_for_good<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, by: (&str, &AccessSet), wanted: Grant) -> Done<Grant> {
    let given = handed_out(c, akteure, by, wanted).await?;
    if given.not_after.is_some() {
        return Err(fail(Code::Forbidden, "not allowed"));
    }
    Ok(given)
}

/// What the log says of a new invitation.
pub(super) fn made<'a>(me: &'a Caller, row: &'a InviteRow) -> Event<'a> {
    Event {
        actor: Some(&me.person.id),
        org: Some(&row.org_id),
        aktion: row.aktion_id.as_deref(),
        action: "invite.create",
        target: Some(&row.id),
        detail: Some(&row.role),
    }
}

/// `GET /v6/invites?aktion=<id>`: the invitations the caller may manage, and their own.
pub async fn list<D: Db>(c: &Ctx<'_, D>) -> Done {
    let me = c.me()?;
    let id = c.request.query("aktion").ok_or_else(|| fail(Code::InvalidRequest, "aktion missing"))?;
    let aktion = aktionen::get(c.db, &id).await?.ok_or_else(|| fail(Code::NotFound, "aktion not found"))?;
    let mut out = Vec::new();
    for row in invites::of_aktion(c.db, &aktion.org_id, &aktion.id).await? {
        if let Some(scope) = row.invite().map(|i| i.scope) {
            if row.created_by == me.person.id || fm_identity::decide(&me.access, c.now(), Action::ManagePeople, &Resource::of_scope(&scope)).is_allowed() {
                out.push(public(&row));
            }
        }
    }
    Ok(Response::json(200, &json!({ "invites": out })))
}

/// The invitation, if `me` may withdraw or change it: their own, or one into a place whose people they manage.
pub(super) async fn managed<D: Db>(c: &Ctx<'_, D>, me: &Caller, id: &str) -> Done<InviteRow> {
    let row = invites::get(c.db, id).await?.ok_or_else(|| fail(Code::NotFound, "not found"))?;
    let scope = row.invite().map(|i| i.scope).ok_or_else(|| fail(Code::Internal, "invitation unreadable"))?;
    if row.created_by != me.person.id {
        c.allow(Action::ManagePeople, &Resource::of_scope(&scope))?;
    }
    Ok(row)
}

/// `DELETE /v6/invites/:id`: withdraws an invitation (people who redeemed it keep what they got; revoke their grants to end that).
pub async fn revoke<D: Db>(c: &Ctx<'_, D>, id: &str) -> Done {
    let me = c.me()?;
    let row = managed(c, me, id).await?;
    invites::revoke(c.db, id, c.now()).await?;
    audit::record(
        c.db,
        c.now(),
        &Event {
            actor: Some(&me.person.id),
            org: Some(&row.org_id),
            aktion: row.aktion_id.as_deref(),
            action: "invite.revoke",
            target: Some(id),
            detail: None,
        },
    )
    .await?;
    Ok(Response::json(200, &json!({ "ok": true })))
}

/// `PATCH /v6/invites/:id` `{label?, valid_hours?, max_uses?}`: an open invitation gets another name, holds from now for so many hours, or
/// for so many uses (never fewer than it has had). Who may withdraw it may change it.
pub async fn change<D: Db>(c: &Ctx<'_, D>, id: &str) -> Done {
    let me = c.me()?;
    let body = c.body(2_000)?;
    let row = managed(c, me, id).await?;
    if row.revoked_at.is_some() {
        return Err(fail(Code::NotFound, "not found"));
    }
    let label = label_in(&body)?.unwrap_or_else(|| row.label.clone());
    let not_after = match opt_int(&body, "valid_hours", 1, 24 * 365)? {
        Some(h) => Some(c.now() + h * 3_600_000),
        None => row.not_after,
    };
    let max_uses = match opt_int(&body, "max_uses", 1, 100_000)? {
        Some(n) if (n as u32) < row.uses => return Err(fail(Code::InvalidRequest, "fewer uses than it has had")),
        Some(n) => Some(n as u32),
        None => row.max_uses,
    };
    if !invites::change(c.db, &row, &label, not_after, max_uses).await? {
        return Err(fail(Code::NotFound, "not found"));
    }
    audit::record(
        c.db,
        c.now(),
        &Event {
            actor: Some(&me.person.id),
            org: Some(&row.org_id),
            aktion: row.aktion_id.as_deref(),
            action: "invite.change",
            target: Some(id),
            detail: None,
        },
    )
    .await?;
    let changed = InviteRow { label, not_after, max_uses, ..row };
    Ok(Response::json(200, &json!({ "invite": public(&changed) })))
}

/// Is there a right among these that gives the same at the same place, for as long?
fn holds(access: &AccessSet, now: u64, wanted: &Grant) -> bool {
    let until = |g: &Grant| g.not_after.unwrap_or(u64::MAX);
    access.active(now).any(|g| until(g) >= until(wanted) && Grant { not_after: None, ..g.clone() } == Grant { not_after: None, ..wanted.clone() })
}

/// The answer to who redeemed `row`: who they are now, and where the invitation leads.
async fn redeemed<D: Db>(c: &Ctx<'_, D>, row: &InviteRow, who: (&Person, &Session), grant_id: Option<&str>) -> Done<Value> {
    let aktion = match row.aktion_id.as_deref() {
        Some(id) => aktionen::get(c.db, id).await?.map(|a| json!({ "id": a.id, "org_id": a.org_id, "name": a.name })),
        None => None,
    };
    Ok(json!({ "me": super::accounts::me_json(c, who.0, who.1).await?, "aktion": aktion, "lauf": row.lauf_id, "grant_id": grant_id }))
}

/// `POST /v6/invites/redeem` `{code, label?, display_name?}`: no sign-in needed. A device without account becomes a guest; a signed-in person
/// gets the grant added; whoever has it already, or may be in the Lauf of the link, gets none and takes no place, the link only leads there.
/// Invitations for owners and admins need a signed-in person (an account), never a guest.
pub async fn redeem<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A) -> Done {
    let keys = [brake::place(c.request, "redeem", brake::PLACE)];
    let body = c.body(2_000)?;
    let typed = super::text(&body, "code", 40)?;
    let invalid = || fail(Code::InviteInvalid, "invitation not valid");
    // only a code that does not exist is a wrong guess: a whole group may come with a link that has run out
    let row = brake::guard(c.db, c.env, &keys, async {
        let code = invite::normalize(&typed).ok_or_else(invalid)?;
        invites::by_code_hash(c.db, &invite::hash_code(&code)).await?.ok_or_else(invalid)
    })
    .await?;
    let now = c.now();
    let invitation = row.invite().ok_or_else(invalid)?;
    invitation.check(now).map_err(|_| invalid())?;
    let existing = c.caller.as_ref();
    if matches!(invitation.role, Role::Owner | Role::Admin) && existing.is_none_or(|e| e.person.kind != "person") {
        return Err(fail(Code::Unauthorized, "sign in with your account to accept this invitation"));
    }
    if let (Some(e), Scope::Lauf { org, aktion, lauf }) = (existing, &invitation.scope) {
        if akteur::may_join(c, akteure, (&e.person.id, &e.access), (&org.0, &aktion.0, lauf)).await? {
            return Ok(Response::json(200, &redeemed(c, &row, (&e.person, &e.session), None).await?));
        }
    }
    // whoever has exactly this right at this very place already (a stronger one does not count) is only led there: the same link is opened again and
    // again, and with it nobody takes a second place
    let wanted = invitation.grant_for(now);
    if let Some(e) = existing.filter(|e| holds(&e.access, now, &wanted)) {
        return Ok(Response::json(200, &redeemed(c, &row, (&e.person, &e.session), None).await?));
    }
    // it is worth what its maker may hand out now: somebody whose rights ended has no way back in, nor for others, through a link of theirs
    let maker = access_of(c.db, &row.created_by, now).await?;
    let grant = handed_out(c, akteure, (&row.created_by, &maker), wanted).await;
    let grant = grant.map_err(|failure| if failure.code == Code::Unavailable { failure } else { invalid() })?;
    // once more with what it really gives: a maker whose own right ends cuts it short, and that is what was given the first time
    if let Some(e) = existing.filter(|e| holds(&e.access, now, &grant)) {
        return Ok(Response::json(200, &redeemed(c, &row, (&e.person, &e.session), None).await?));
    }
    if !invites::take_place(c.db, &row, now).await? {
        return Err(invalid());
    }
    // a signed-in device keeps its person and session; a device without account becomes a guest with a new session
    let mut writes = Vec::new();
    let (person, session, set_cookie) = match existing {
        Some(e) => (e.person.clone(), e.session.clone(), None),
        None => {
            let name = clean_name(&opt_text(&body, "display_name", 60)?.unwrap_or_default(), "Gast");
            let guest = Person { id: c.env.id("p"), kind: "guest".into(), handle: None, display_name: name, created_at: now, disabled_at: None };
            let label = opt_text(&body, "label", 60)?.unwrap_or_default();
            let opening = session::new(c.env, &guest.id, "invite", &label);
            writes.extend([persons::insert_stmt(&guest), opening.insert]);
            (guest, opening.session, Some(opening.set_cookie))
        }
    };
    let grant_id = c.env.id("g");
    let event = Event {
        actor: Some(&person.id),
        org: Some(&row.org_id),
        aktion: row.aktion_id.as_deref(),
        action: "invite.redeem",
        target: Some(&row.id),
        detail: Some(&row.role),
    };
    let of_grant = writes.len();
    writes.extend([
        grants::insert_stmt(&grant_id, &person.id, &grant, Some(&row.created_by), Some(&row), now),
        audit::record_if_stmt(now, &event, "EXISTS (SELECT 1 FROM grants WHERE id = ?)", params![grant_id.as_str()]),
    ]);
    // (renewed at this very moment: the code was worth nothing any more. A guest made for it has no right and nobody holds their session.)
    if c.db.batch(&writes).await?.get(of_grant) != Some(&1) {
        return Err(invalid());
    }
    if set_cookie.is_some() {
        session::opened(c.db, c.env).await;
    } else {
        // a person who was here already: their open connections still have the rights of before
        super::akteur::kick_grant(c, &row.org_id, row.aktion_id.as_deref(), &person.id).await?;
    }
    let mut response = Response::json(200, &redeemed(c, &row, (&person, &session), Some(&grant_id)).await?);
    if let Some(cookie) = set_cookie {
        response.set_header("set-cookie", &cookie);
    }
    Ok(response)
}
