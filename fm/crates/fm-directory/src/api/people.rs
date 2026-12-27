//! The people of an Aktion and their grants; changing and ending a grant; the audit log.
use super::{invites::refusal, opt_capabilities, Ctx};
use crate::directory::audit::Event;
use crate::{
    directory::{
        aktionen, audit,
        grants::{self, GrantRow},
    },
    error::{fail, Code, Done},
};
use fm_host::{db::Db, http::response::Response};
use fm_identity::{decide, hand_out, may_take, Action, Grant, OrgId, Resource, Role};
use serde_json::{json, Value};

/// When somebody was here is told no finer than this: it is for finding devices nobody uses any more, not for watching people.
fn to_the_hour(at: u64) -> u64 {
    at - at % 3_600_000
}

/// `GET /v6/aktionen/:id/people`: everybody with a grant here, as far as the caller may manage them, and when a device of theirs last called.
pub async fn list<D: Db>(c: &Ctx<'_, D>, aktion_id: &str) -> Done {
    let me = c.me()?;
    let aktion = aktionen::get(c.db, aktion_id).await?.ok_or_else(|| fail(Code::NotFound, "not found"))?;
    let now = c.now();
    let mut people = Vec::new();
    for m in grants::members_of_aktion(c.db, &aktion.org_id, &aktion.id, now).await? {
        let Some(g) = m.grant.grant() else { continue };
        if decide(&me.access, now, Action::ManagePeople, &Resource::of_scope(&g.scope)).is_allowed() {
            people.push(json!({
                "grant_id": m.grant.id, "person_id": m.grant.person_id, "display_name": m.display_name, "kind": m.kind,
                "role": g.role.as_str(), "scope": g.scope, "not_after": g.not_after, "plus": g.plus, "minus": g.minus, "created_at": m.grant.created_at, "last_seen_at": m.last_seen_at.map(to_the_hour),
            }));
        }
    }
    if people.is_empty() {
        // someone who may not manage anybody here learns nothing, not even that the Aktion exists
        c.allow(Action::ManagePeople, &Resource::aktion(&OrgId::new(&aktion.org_id), &fm_identity::AktionId::new(&aktion.id)))?;
    }
    Ok(Response::json(200, &json!({ "people": people })))
}

/// The grant with this id, if it has not ended.
async fn held<D: Db>(c: &Ctx<'_, D>, id: &str) -> Done<(GrantRow, Grant)> {
    let row = grants::get(c.db, id).await?.filter(|r| r.revoked_at.is_none() && r.not_after.is_none_or(|end| c.now() < end));
    let row = row.ok_or_else(|| fail(Code::NotFound, "not found"))?;
    let grant = row.grant().ok_or_else(|| fail(Code::Internal, "grant unreadable"))?;
    Ok((row, grant))
}

/// May the caller take this grant of somebody else away, or change it? Who manages nobody there does not learn that it exists.
fn takes<D: Db>(c: &Ctx<'_, D>, grant: &Grant) -> Done<()> {
    let me = c.me()?;
    if !decide(&me.access, c.now(), Action::ManagePeople, &Resource::of_scope(&grant.scope)).is_allowed() {
        return Err(fail(Code::NotFound, "not found"));
    }
    if !may_take(&me.access, c.now(), grant).is_allowed() {
        return Err(fail(Code::Forbidden, "not allowed"));
    }
    Ok(())
}

/// `PATCH /v6/grants/:id` `{plus?, minus?, not_after?}`: single capabilities of one person switched on or off, and until when the grant holds (`null`: until
/// revoked). What is absent stays. The changed grant must be one the caller could hand out, and lasts no longer than their own; nobody changes
/// their own.
pub async fn change<D: Db>(c: &Ctx<'_, D>, id: &str) -> Done {
    let me = c.me()?;
    let body = c.body(2_000)?;
    let (row, g) = held(c, id).await?;
    if row.person_id == me.person.id {
        return Err(fail(Code::Forbidden, "nobody changes their own rights"));
    }
    takes(c, &g)?;
    let not_after = match body.get("not_after") {
        None => g.not_after,
        Some(Value::Null) => None,
        Some(at) => Some(at.as_u64().filter(|at| *at > c.now()).ok_or_else(|| fail(Code::InvalidRequest, "not_after: a time to come"))?),
    };
    let wanted = Grant {
        plus: opt_capabilities(&body, "plus")?.unwrap_or_else(|| g.plus.clone()),
        minus: opt_capabilities(&body, "minus")?.unwrap_or_else(|| g.minus.clone()),
        not_after,
        ..g
    };
    let to = hand_out(&me.access, c.now(), wanted).map_err(refusal)?;
    if !grants::change(c.db, id, &to).await? {
        return Err(fail(Code::NotFound, "not found"));
    }
    super::akteur::kick_grant(c, &row.org_id, row.aktion_id.as_deref(), &row.person_id).await?;
    let event = Event {
        actor: Some(&me.person.id),
        org: Some(&row.org_id),
        aktion: row.aktion_id.as_deref(),
        action: "grant.change",
        target: Some(id),
        detail: Some(&row.role),
    };
    audit::record(c.db, c.now(), &event).await?;
    Ok(Response::json(200, &json!({ "grant": to })))
}

/// `DELETE /v6/grants/:id`: ends a grant. Allowed for whoever could hand that role out there, and for the holder (leaving). The last owner stays.
pub async fn revoke<D: Db>(c: &Ctx<'_, D>, id: &str) -> Done {
    let me = c.me()?;
    let (row, g) = held(c, id).await?;
    if row.person_id != me.person.id {
        takes(c, &g)?;
    }
    if !grants::revoke(c.db, id, c.now()).await? {
        return Err(if g.role == Role::Owner { fail(Code::Conflict, "the last owner cannot be removed") } else { fail(Code::NotFound, "not found") });
    }
    super::akteur::kick_grant(c, &row.org_id, row.aktion_id.as_deref(), &row.person_id).await?;
    audit::record(
        c.db,
        c.now(),
        &Event {
            actor: Some(&me.person.id),
            org: Some(&row.org_id),
            aktion: row.aktion_id.as_deref(),
            action: "grant.revoke",
            target: Some(id),
            detail: Some(&row.role),
        },
    )
    .await?;
    Ok(Response::json(200, &json!({ "ok": true })))
}

/// `GET /v6/audit?org=<id>&before=<seq>`: the log of an Organisation, for owners. `GET /v6/audit?mine=1`: what the caller did with their own account.
pub async fn audit_log<D: Db>(c: &Ctx<'_, D>) -> Done {
    let me = c.me()?;
    let before = c.request.query("before").and_then(|b| b.parse().ok());
    if c.request.query("mine").is_some() {
        let entries = audit::list_by_actor(c.db, &me.person.id, before, 100).await?;
        return Ok(Response::json(200, &json!({ "entries": entries })));
    }
    let org = c.request.query("org").ok_or_else(|| fail(Code::InvalidRequest, "org missing"))?;
    c.allow(Action::ManageSecurity, &Resource::organisation(&OrgId::new(&org)))?;
    let entries = audit::list(c.db, &org, before, 100).await?;
    Ok(Response::json(200, &json!({ "entries": entries })))
}
