//! What happens when the platform does not derive a password: nobody gets in, nothing is stored, and it does not count as a wrong password.
mod support;
use fm_host::{
    db::{stmt, Db},
    params,
};
use serde_json::json;
use support::*;

const PASSWORD: &str = "correct horse battery";

fn sign_in(w: &World, handle: &str, password: &str) -> Reply {
    w.post("/v6/session/password", json!({ "handle": handle, "password": password }), None)
}

#[test]
fn nobody_signs_in_while_the_derivation_fails() {
    let w = World::new();
    w.organisation("anna");
    w.kdf_refuses.set(true);
    // more often than the brake allows failures: a check that did not happen is no failure
    for _ in 0..10 {
        for (handle, password) in [("anna", PASSWORD), ("anna", "wrong wrong wrong"), ("nobody", "wrong wrong wrong")] {
            let r = sign_in(&w, handle, password);
            assert_eq!((r.status, r.code(), r.cookie.is_none()), (503, "unavailable", true), "{handle}");
        }
    }
    assert!(w.errors()[0].contains("kdf: refused"), "the log says why");
    w.kdf_refuses.set(false);
    assert_eq!(sign_in(&w, "anna", "wrong wrong wrong").code(), "invalid_credentials");
    assert_eq!(sign_in(&w, "anna", PASSWORD).status, 200);
}

#[test]
fn a_password_that_cannot_be_derived_is_not_stored() {
    let w = World::new();
    let (cookie, _) = w.organisation("anna");
    w.kdf_refuses.set(true);
    let body = json!({ "name": "Verein", "owner": { "handle": "bernd", "password": PASSWORD } });
    let made = w.call_with("POST", "/v6/organisations", Some(body.clone()), None, &[("x-setup-key", SETUP_KEY)]);
    assert_eq!((made.status, made.cookie.is_none()), (503, true));
    let changed = w.post("/v6/me/password", json!({ "current": PASSWORD, "new": "a new long password" }), Some(&cookie));
    assert_eq!(changed.status, 503);
    w.kdf_refuses.set(false);
    assert_eq!(sign_in(&w, "anna", PASSWORD).status, 200, "the old password stays");
    let made = w.call_with("POST", "/v6/organisations", Some(body), None, &[("x-setup-key", SETUP_KEY)]);
    assert_eq!(made.status, 201, "the name is still free");
}

/// Before the fix a failed derivation was stored as an empty hash, and the next failed one fitted it: any password opened the account.
#[test]
fn an_account_with_an_empty_hash_stays_shut() {
    let w = World::new();
    let (cookie, _) = w.organisation("anna");
    for iterations in [310_000, 1000] {
        let empty = format!("pbkdf2-sha256${iterations}$AwMDAwMDAwMDAwMDAwMDAw$");
        let set = stmt("UPDATE passwords SET hash = ? WHERE person_id = ?", params![empty, w.who(&cookie)]);
        assert_eq!(futures::executor::block_on(w.app.db.batch(&[set])).unwrap(), [1]);
        for refuses in [true, false] {
            w.kdf_refuses.set(refuses);
            for password in [PASSWORD, "wrong wrong wrong"] {
                assert!(sign_in(&w, "anna", password).cookie.is_none(), "refuses: {refuses}");
            }
        }
    }
}
