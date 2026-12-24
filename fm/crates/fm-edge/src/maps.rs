//! Prepared map (`fm-city`, ARCHITEKTUR.md §5): plain files of a Worker of their own, reached through the binding `KARTEN`. That Worker has no
//! address, so the files are only for who may draw a Gebiet: which places are prepared says where a group works. A link without that
//! Worker, or a cell nobody prepared, answers 404, and the device asks the map source itself.
use crate::convert;
use fm_directory::{auth, env::Env, pieces};
use fm_host::{db::Db, http::request::Request};
use fm_maps::prepared::{is_path, ROUTE};
use worker::{Env as CfEnv, Response, Result};

/// `Some(path)` for a file under `/v7/karte/`.
pub fn path_in(path: &str) -> Option<&str> {
    path.strip_prefix(ROUTE).filter(|p| is_path(p))
}

pub async fn get<D: Db>(cf: &CfEnv, db: &D, env: &Env, request: &Request, path: &str) -> Result<Response> {
    let allowed = match auth::resolve(db, env, request).await {
        Ok(caller) => pieces::may_store(caller.as_ref(), env.now()),
        Err(failure) => Err(failure),
    };
    if let Err(failure) = allowed {
        return convert::response_of(failure.response());
    }
    let Ok(files) = cf.service("KARTEN") else { return Response::error("not found", 404) };
    // the host of the address is never looked up: the binding is the Worker
    let mut file = files.fetch(format!("https://karten/{path}"), None).await?;
    match file.status_code() {
        200 => {
            let mut response = Response::from_bytes(file.bytes().await?)?;
            response.headers_mut().set("x-content-type-options", "nosniff")?;
            // the device keeps the piece itself, by its name; a list changes when the city is prepared again
            response.headers_mut().set("cache-control", "private, no-store")?;
            Ok(response)
        }
        404 => Response::error("not found", 404),
        _ => Response::error("the prepared map does not answer", 502),
    }
}
