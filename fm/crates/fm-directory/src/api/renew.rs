//! A new link in the place of one that went to the wrong people: the same invitation with another code.
use super::{
    akteur,
    invites::{handed_out, handed_out_for_good, managed, public, refusal},
    opt_int, Ctx,
};
use crate::{
    akteur::{Akteure, Kick},
    directory::{
        audit::{self, Event},
        grants::{self, Joined},
        invites::{self, InviteRow},
    },
    error::{fail, Code, Done},
    seal,
};
use fm_host::{db::Db, http::response::Response, params};
use fm_identity::{invite, may_put_out, Decision, Grant};
use serde_json::{json, Value};

/// `POST /v6/invites/:id/renew` `{rejoin?, valid_hours?}`: the invitation gets a new code, and the old one is worth nothing from now on. All its places are
/// there again. It ends when it would have, or after `valid_hours`; one that has run out needs them. It is the caller's then, so they must be able to
/// hand it out themselves.
///
/// Whoever came in stays, unless `rejoin`: then everybody who came into this place in this role by a link is out, by this one or another, and comes
/// back with the new code. The caller stays. That needs the right to take these people out.
pub async fn renew<D: Db, A: Akteure>(c: &Ctx<'_, D>, akteure: &A, id: &str) -> Done {
    let me = c.me()?;
    let body = c.body(200)?;
    let rejoin = match body.get("rejoin") {
        None | Some(Value::Null) => false,
        Some(v) => v.as_bool().ok_or_else(|| fail(Code::InvalidRequest, "rejoin: true or false"))?,
    };
    let row = managed(c, me, id).await?;
    let gone = || fail(Code::NotFound, "not found");
    let kept = row.invite().filter(|i| !i.revoked).ok_or_else(gone)?;
    let now = c.now();
    let not_after = opt_int(&body, "valid_hours", 1, 24 * 365)?.map(|h| now + h * 3_600_000).or(row.not_after);
    if not_after.is_some_and(|end| end <= now) {
        return Err(fail(Code::InvalidRequest, "it has run out: valid_hours missing"));
    }
    if let (true, Decision::Deny(denial)) = (rejoin, may_put_out(&me.access, now, kept.role, &kept.scope)) {
        return Err(refusal(denial));
    }
    // (how much it is worth is asked again of everybody who comes with it)
    let wanted = Grant { plus: kept.plus.clone(), minus: kept.minus.clone(), ..Grant::new(kept.role, kept.scope.clone()) };
    let by = (me.person.id.as_str(), &me.access);
    match row.code_sealed {
        Some(_) => handed_out_for_good(c, akteure, by, wanted).await?,
        None => handed_out(c, akteure, by, wanted).await?,
    };

    let code = invite::new_code(&c.env.bytes::<{ invite::CODE_LEN }>());
    // (a link that is shown again and again keeps its code: the new one now)
    let code_sealed = match row.code_sealed {
        Some(_) => Some(seal::seal(&seal::key_of(&c.env.config)?, &c.env.bytes::<12>(), code.as_bytes())),
        None => None,
    };
    let created_by = me.person.id.clone();
    let renewed = InviteRow { code_hash: invite::hash_code(&code), uses: 0, not_after, created_by, created_at: now, code_sealed, ..row.clone() };
    let joined = Joined { scope: &kept.scope, role: kept.role, keep: &me.person.id, now };
    let (mut out, mut aktionen) = (Vec::new(), Vec::new());
    if rejoin {
        out = grants::joined(c.db, &joined).await?;
        aktionen = akteur::aktionen_of(c, &row.org_id, row.aktion_id.as_deref()).await?;
    }
    let event = Event {
        actor: Some(&me.person.id),
        org: Some(&row.org_id),
        aktion: row.aktion_id.as_deref(),
        action: if rejoin { "invite.renew.rejoin" } else { "invite.renew" },
        target: Some(id),
        detail: Some(&row.role),
    };
    // one step: nobody is put out without a new link. Whose connections to close was read before, so nothing after it can fail.
    // (who comes in between by the old code loses the right as well; their connection ends at the next question about everybody, within a minute, or five
    // if the directory does not answer: `fm_aktion::channel::standing`)
    let mut steps = vec![
        invites::renew_stmt(&row.code_hash, &renewed),
        audit::record_if_stmt(now, &event, "EXISTS (SELECT 1 FROM invites WHERE code_hash = ?)", params![renewed.code_hash.as_str()]),
    ];
    if rejoin {
        steps.push(grants::revoke_joined_stmt(&joined, &renewed));
    }
    if c.db.batch(&steps).await?.first() != Some(&1) {
        return Err(gone());
    }
    if !out.is_empty() {
        aktionen.iter().for_each(|aktion| c.kick(aktion, Kick::people(&out)));
    }
    Ok(Response::json(200, &json!({ "invite": public(&renewed), "code": invite::display(&code), "link": format!("/beitreten/{code}"), "out": out.len() })))
}
