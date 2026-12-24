//! The platform's requests and responses to those of the server of 6 and back. Nothing here decides anything.
use fm_host::http::{request::Request, response::Response};
use futures_util::TryStreamExt;
use worker::{Headers, Method, Request as CfRequest, RequestInit, Response as CfResponse, Result};

/// The request without its body: enough to say who asks and what for.
pub fn head_of(req: &CfRequest) -> Result<Request> {
    let headers = req.headers().entries().map(|(k, v)| (k.to_ascii_lowercase(), v)).collect();
    Ok(Request { method: req.method().to_string(), url: req.url()?.to_string(), headers, body: Vec::new() })
}

/// The body, read no further than `most` bytes: `None` when it is larger. What the request says about its length is believed only when it
/// is too much.
pub async fn body_of(req: &mut CfRequest, most: usize) -> Result<Option<Vec<u8>>> {
    if req.inner().body().is_none() {
        return Ok(Some(Vec::new()));
    }
    if req.headers().get("content-length")?.and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| n > most) {
        return Ok(None);
    }
    let (mut stream, mut body) = (req.stream()?, Vec::new());
    while let Some(chunk) = stream.try_next().await? {
        if body.len() + chunk.len() > most {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

pub fn response_of(response: Response) -> Result<CfResponse> {
    let headers = Headers::new();
    for (name, value) in &response.headers {
        headers.append(name, value)?;
    }
    Ok(CfResponse::from_bytes(response.body)?.with_status(response.status).with_headers(headers))
}

/// A request to a Durable Object: only what the object is meant to see.
pub fn internal_request(request: &Request) -> Result<CfRequest> {
    let headers = Headers::new();
    for (name, value) in &request.headers {
        headers.append(name, value)?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::from(request.method.clone())).with_headers(headers);
    if !request.body.is_empty() {
        init.with_body(Some(js_sys::Uint8Array::from(request.body.as_slice()).into()));
    }
    CfRequest::new_with_init(&request.url, &init)
}

pub async fn answer_of(mut answer: CfResponse) -> Result<Response> {
    let headers = answer.headers().entries().map(|(k, v)| (k.to_ascii_lowercase(), v)).collect();
    let body = answer.bytes().await.unwrap_or_default();
    Ok(Response { status: answer.status_code(), headers, body })
}
