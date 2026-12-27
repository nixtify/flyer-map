//! How people prove who they are: [`account`], [`invite`], [`token`], [`totp`], [`passkey`], [`recovery`].
//!
//! The rights (roles, scopes, grants, `decide`) are the crate `fm-rights` and are passed on from here under their old
//! names, so that there is one copy of them.
//!
//! Everything here is pure. Time comes in as milliseconds, randomness as bytes: the caller owns the clock and the entropy source.
pub mod account;
pub mod b64;
pub mod invite;
pub mod passkey;
pub mod recovery;
pub mod token;
pub mod totp;

pub use fm_rights::{
    decide, hand_out, may_enter, may_grant, may_put_out, may_take, AccessSet, Action, AktionId, Aufgabe, Capability, Decision, Denial, GebietId, Grant,
    GruppeId, LaufId, OrgId, Resource, Role, Scope, ScopeColumns,
};
