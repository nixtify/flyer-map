//! The Abhol-Link of an Aktion: one link for everybody who helps to collect, in every Gebiet and in no Gruppe. Whoever may let people collect without an end
//! gets the same one, today and next week, on whatever device they are; so its code is kept, sealed.
use super::{
    invites::{handed_out, made, new_row, public},
    opt_int, Ctx,
};
use crate::{
    akteur::Akteure,
    auth::caller::access_of,
    directory::{
        aktionen, audit,
        invites::{self, InviteRow},
    },
    error::{fail, Code, Done},
    seal,
};
use fm_host::{db::Db, http::response::Response};
use fm_identity::{invite, AktionId, Grant, OrgId, Role, Scope};
use serde_json::{json, Value};

/// How long it holds if nobody says otherwise: collecting is one day, but the link is on paper before.
const HOURS: u64 = 90 * 24;
/// So many can come in by one link.
const PLACES: u32 = 10_000;

fn to_collect(org: &str, aktion: &str) -> Grant {
    Grant::new(Role::Helper, Scope::Aktion { org: OrgId::new(org), aktion: AktionId::new(aktion) })
}

/// What the caller may hand out here: everybody else does not learn whether there is a link.
async fn allowed<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, aktion_id: &str) -> Done<Grant> {
    let me = c.me()?;
    let aktion = aktionen::get(c.db, aktion_id).await?.ok_or_else(|| fail(Code::NotFound, "not found"))?;
    let grant = to_collect(&aktion.org_id, &aktion.id);
    // the link outlives the day: a right that ends does not hand it out
    if handed_out(c, akteure, (&me.person.id, &me.access), grant.clone()).await?.not_after.is_some() {
        return Err(fail(Code::Forbidden, "not allowed"));
    }
    Ok(grant)
}

/// The sealed link of an Aktion, if it serves, and the ids of those that keep a code and do not.
struct Kept {
    open: Option<(InviteRow, String)>,
    stale: Vec<String>,
}

/// The link that is there and still lets people in, with its code.
async fn kept<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, grant: &Grant) -> Done<Kept> {
    let mut found = Kept { open: None, stale: Vec::new() };
    let Scope::Aktion { org, aktion } = &grant.scope else { return Ok(found) };
    let key = seal::key_of(&c.env.config)?;
    for row in invites::of_aktion(c.db, &org.0, &aktion.0).await? {
        let Some(sealed) = &row.code_sealed else { continue };
        // (the code must be the one that lets people in: a renewed link has another)
        let code = seal::open(&key, sealed).and_then(|plain| String::from_utf8(plain).ok()).filter(|code| invite::hash_code(code) == row.code_hash);
        if let Some(code) = code.filter(|_| row.invite().is_some_and(|i| i.check(c.now()).is_ok())) {
            // a link is worth what its maker may still hand out: that of somebody who left opens nothing
            let maker = access_of(c.db, &row.created_by, c.now()).await?;
            if handed_out(c, akteure, (&row.created_by, &maker), grant.clone()).await.is_ok_and(|given| given.not_after.is_none()) {
                found.open = Some((row, code));
                return Ok(found);
            }
        }
        found.stale.push(row.id);
    }
    Ok(found)
}

fn shown(row: &InviteRow, code: &str) -> Value {
    json!({ "invite": public(row), "code": invite::display(code) })
}

/// `GET /v6/aktionen/:id/abhollink`: the link with its code, or `null` if there is none that lets people in.
pub async fn show<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, aktion: &str) -> Done {
    let grant = allowed(c, akteure, aktion).await?;
    let link = kept(c, akteure, &grant).await?.open.map(|(row, code)| shown(&row, &code));
    Ok(Response::json(200, &json!({ "abhollink": link })))
}

/// `POST /v6/aktionen/:id/abhollink` `{valid_hours?}`: the same, but there is one afterwards. One that is there stays as it is.
pub async fn ensure<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, aktion: &str) -> Done {
    let grant = allowed(c, akteure, aktion).await?;
    let hours = opt_int(&c.body(200)?, "valid_hours", 1, 24 * 365)?.unwrap_or(HOURS);
    let there = kept(c, akteure, &grant).await?;
    if let Some((row, code)) = there.open {
        return Ok(Response::json(200, &json!({ "abhollink": shown(&row, &code) })));
    }
    let me = c.me()?;
    let code = invite::new_code(&c.env.bytes::<{ invite::CODE_LEN }>());
    let sealed = seal::seal(&seal::key_of(&c.env.config)?, &c.env.bytes::<12>(), code.as_bytes());
    let new = new_row(c, me, &grant, &code, "Abhol-Link".into(), PLACES, c.now() + hours * 3_600_000);
    let row = InviteRow { code_sealed: Some(sealed), ..new };
    let ours = invites::insert_abhollink(c.db, &row, &there.stale).await?;
    if ours {
        audit::record(c.db, c.now(), &made(me, &row)).await?;
    }
    // whoever of two at once came second shows the link of the first
    let (row, code) = kept(c, akteure, &grant).await?.open.ok_or_else(|| fail(Code::Unavailable, "try again"))?;
    Ok(Response::json(if ours { 201 } else { 200 }, &json!({ "abhollink": shown(&row, &code) })))
}
