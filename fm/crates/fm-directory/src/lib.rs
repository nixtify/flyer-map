//! The directory of Flyer Map: people, sign-in (password, passkeys, a second factor,
//! recovery), sessions, invitations, grants and the audit, under `/v6`, over the D1 database; and the way to the Aktion of each Aktion.
//!
//! `akteur` (directory → Aktion: the link that says who asks, the kick that ends connections), `directory` (queries on the database, one
//! file per table), `auth` (sign-in ceremonies and the caller of a request), `api` (the HTTP handlers), `app` (puts a request through:
//! origin check, caller, route, log line). Storage, time, randomness and key derivation come in through `Env` and `fm_host::db`.
pub mod akteur;
pub mod api;
pub mod app;
pub mod auth;
pub mod config;
pub mod directory;
pub mod env;
pub mod error;
pub mod kdf;
pub mod link;
pub mod pieces;
pub mod seal;

pub use app::App;
pub use env::Env;

/// The directory schema, applied by tools and tests (`wrangler d1 migrations` uses the same files).
pub const SCHEMA: &str = concat!(
    include_str!("../migrations/0001_directory.sql"),
    include_str!("../migrations/0002_quota.sql"),
    include_str!("../migrations/0003_capabilities.sql"),
    include_str!("../migrations/0004_laeufe.sql"),
    include_str!("../migrations/0005_meldungen.sql"),
    include_str!("../migrations/0007_einsammeln.sql"),
    include_str!("../migrations/0008_einrichtung.sql"),
    include_str!("../migrations/0009_rueckmeldung.sql"),
    include_str!("../migrations/0010_bereich.sql"),
    include_str!("../migrations/0011_bild.sql")
);
