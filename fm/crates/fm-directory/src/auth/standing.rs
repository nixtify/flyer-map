//! What the Aktion asks about those who are connected to it: is their session still live, and what may they do here now?
use super::caller::access;
use crate::{
    directory::{
        grants::{self, GrantRow},
        sessions,
    },
    link::Link,
};
use fm_host::db::{decode, Db, DbError};
use fm_identity::AccessSet;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The live ones of `sessions`, each with the rights its link would carry if it came in now. Who is missing is no longer signed in. One trip.
pub async fn standing<D: Db>(db: &D, now: u64, (org, aktion): (&str, &str), of: &[String]) -> Result<BTreeMap<String, AccessSet>, DbError> {
    #[derive(Deserialize)]
    struct Live {
        id: String,
        person_id: String,
    }
    let ids = serde_json::json!(of).to_string();
    let [live, held] = db.read([sessions::live_among_stmt(&ids, now), grants::live_among_stmt(&ids, org, now)]).await?;
    let mut rows: BTreeMap<String, Vec<GrantRow>> = BTreeMap::new();
    for row in decode::<GrantRow>(held)? {
        rows.entry(row.person_id.clone()).or_default().push(row);
    }
    let access_of = |s: &Live| Link::new(org, aktion, &s.person_id, &s.id, &access(rows.get(&s.person_id).map_or(&[], Vec::as_slice))).access;
    Ok(decode::<Live>(live)?.into_iter().map(|s| (s.id.clone(), access_of(&s))).collect())
}
