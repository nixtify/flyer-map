//! A new link in the place of one that went to the wrong people: the same invitation with another code.
use super::{
    akteur,
    invites::{handed_out, managed, public},
    people::takes,
    Ctx,
};
use crate::{
    akteur::{Akteure, Kick},
    directory::{
        audit::{self, Event},
        grants,
        invites::{self, InviteRow},
    },
    error::{fail, Code, Done},
};
use fm_host::{db::Db, http::response::Response};
use fm_identity::{invite, Grant, Role};
use serde_json::{json, Value};

/// An invitation is not renewed for longer than one can be made for.
const LONGEST_MS: u64 = 365 * 24 * 3_600_000;

/// `POST /v6/invites/:id/renew` `{rejoin?}`: the invitation gets a new code, and the old one is worth nothing from now on. It holds as long and as often as
/// it was given for, counted anew, also when it had run out. It is the caller's then, so they must be able to hand it out themselves.
///
/// Whoever came in stays, unless `rejoin`: then everybody who came into this place in this role by a link is out, by this one or an earlier one, and comes
/// back with the new code. The caller stays. That needs the right to manage these people.
pub async fn renew<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, id: &str) -> Done {
    let me = c.me()?;
    let rejoin = match c.body(200)?.get("rejoin") {
        None | Some(Value::Null) => false,
        Some(v) => v.as_bool().ok_or_else(|| fail(Code::InvalidRequest, "rejoin: true or false"))?,
    };
    let row = managed(c, me, id).await?;
    let gone = || fail(Code::NotFound, "not found");
    let kept = row.invite().filter(|i| !i.revoked).ok_or_else(gone)?;
    if rejoin && matches!(kept.role, Role::Owner | Role::Admin) {
        return Err(fail(Code::InvalidRequest, "who runs the place is not put out by a link"));
    }
    let wanted = Grant { plus: kept.plus.clone(), minus: kept.minus.clone(), ..Grant::new(kept.role, kept.scope.clone()) };
    // whoever let guests into a Lauf may renew that link, but putting people out is for who manages them
    if rejoin {
        takes(c, &wanted)?;
    }
    // (how much it is worth is asked again of everybody who comes with it)
    handed_out(c, akteure, (&me.person.id, &me.access), wanted).await?;

    let now = c.now();
    let code = invite::new_code(&c.env.bytes::<{ invite::CODE_LEN }>());
    let renewed = InviteRow {
        code_hash: invite::hash_code(&code),
        uses: 0,
        not_after: row.not_after.map(|end| now + end.saturating_sub(row.created_at).min(LONGEST_MS)),
        created_by: me.person.id.clone(),
        created_at: now,
        ..row.clone()
    };
    if !invites::renew(c.db, &row.code_hash, &renewed).await? {
        return Err(gone());
    }
    let out = if rejoin { grants::revoke_joined(c.db, &kept.scope, kept.role, &me.person.id, now).await? } else { Vec::new() };
    if !out.is_empty() {
        for aktion in akteur::aktionen_of(c, &row.org_id, row.aktion_id.as_deref()).await? {
            c.kick(&aktion, Kick::people(&out));
        }
    }
    let event = Event {
        actor: Some(&me.person.id),
        org: Some(&row.org_id),
        aktion: row.aktion_id.as_deref(),
        action: if rejoin { "invite.renew.rejoin" } else { "invite.renew" },
        target: Some(id),
        detail: Some(&row.role),
    };
    audit::record(c.db, now, &event).await?;
    Ok(Response::json(200, &json!({ "invite": public(&renewed), "code": invite::display(&code), "link": format!("/beitreten/{code}"), "out": out.len() })))
}
