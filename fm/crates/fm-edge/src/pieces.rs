//! Pieces of map in Workers KV (ARCHITEKTUR.md §5; R2 needs a payment method on the account, KV does not): `GET /v7/pieces/<name>` for anyone
//! who can name one (the bytes are their name, so they can be kept for good), `PUT` for a signed-in person who may draw somewhere,
//! so many a day (`fm_directory::pieces`).
//!
//! The edge checks right, size, name (SHA-256 of the bytes) and that the bytes begin like a piece of this format; it does not read the
//! whole piece: a dense cell is 2 MB of JSON, more than the 10 ms of CPU a request has on the free plan. Every device reads and checks a
//! piece in full when it loads one, so bytes that only look like a piece harm no one but who uploaded them. Nothing is derived here.
use crate::convert;
use fm_directory::{
    auth,
    env::Env,
    error::{fail, Code, Failure},
    pieces,
};
use fm_domain::map::is_name;
use fm_host::{db::Db, http::request::Request};
use fm_maps::{looks_like_piece, name_of};
use worker::{kv::KvStore, Response, Result};

/// `Some(name)` for a path under `/v7/pieces/`.
pub fn name_in(path: &str) -> Option<&str> {
    path.strip_prefix("/v7/pieces/").filter(|n| is_name(n))
}

fn kv_failed(e: worker::kv::KvError) -> worker::Error {
    worker::Error::RustError(format!("kv: {e:?}"))
}

pub async fn get(store: &KvStore, name: &str) -> Result<Response> {
    let Some(bytes) = store.get(name).bytes().await.map_err(kv_failed)? else { return Response::error("not found", 404) };
    let mut response = Response::from_bytes(bytes)?;
    response.headers_mut().set("content-type", "application/json")?;
    // anybody who may draw put these bytes there: they are data, whatever they look like
    response.headers_mut().set("x-content-type-options", "nosniff")?;
    response.headers_mut().set("cache-control", "public, max-age=31536000, immutable")?;
    Ok(response)
}

/// Who asks and whether they may comes first, then the body is read: a stranger's megabytes are not worth receiving.
pub async fn put<D: Db>(store: &KvStore, db: &D, env: &Env, request: &Request, req: &mut worker::Request, name: &str) -> Result<Response> {
    let refused = |f: Failure| convert::response_of(f.response());
    let caller = match auth::resolve(db, env, request).await {
        Ok(caller) => caller,
        Err(f) => return refused(f),
    };
    let org = match pieces::may_store(caller.as_ref(), env.now()) {
        Ok(org) => org,
        Err(f) => return refused(f),
    };
    let Some(body) = convert::body_of(req, pieces::MAX_BYTES).await? else { return refused(fail(Code::TooLarge, "piece too large")) };
    if !looks_like_piece(&body) || name_of(&body) != name {
        return Response::error("not a piece of that name", 422);
    }
    // the same bytes again cost nothing: writes are what the free plan counts most tightly, so a piece that is there is not written twice
    if store.get(name).bytes().await.map_err(kv_failed)?.is_some() {
        return Response::empty().map(|r| r.with_status(200));
    }
    let person = caller.map(|c| c.person.id).unwrap_or_default();
    if let Err(f) = pieces::take_one(db, env, &person, &org).await {
        return refused(f);
    }
    store.put_bytes(name, &body).map_err(kv_failed)?.execute().await.map_err(kv_failed)?;
    Response::empty().map(|r| r.with_status(201))
}
