//! The rights of Flyer Map (ARCHITEKTUR.md §4.1).
//!
//! - [`Role`], [`Capability`], [`Scope`], [`Grant`], [`AccessSet`]: what a person or guest may do, where.
//! - [`decide`]: the one function every right goes through, on the server and on the device. Nothing else decides.
//! - [`hand_out`], [`may_grant`], [`may_take`], [`may_put_out`], [`let_in`]: who may give and take which right where (no escalation).
//!
//! Everything here is pure. Time comes in as milliseconds: the caller owns the clock.
mod access;
mod action;
mod grant;
mod ids;
mod resource;
mod role;
mod scope;

pub use access::{decide, hand_out, let_in, may_enter, may_grant, may_put_out, may_take, AccessSet, Decision, Denial, GUEST_MS};
pub use action::Action;
pub use grant::Grant;
pub use ids::{AktionId, GebietId, GruppeId, LaufId, OrgId};
pub use resource::{Aufgabe, Resource};
pub use role::{Capability, Role};
pub use scope::{Scope, ScopeColumns};
