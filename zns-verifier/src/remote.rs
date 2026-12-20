//! A ZNS resolver's answers, as data to compare with the chain.
//!
//! The JSON-RPC wire format (zcashname-sdk) is encoded and decoded here, but
//! the transport is the caller's: [`snapshot_with`] takes any async "POST
//! these bytes, give me the body" function. The CLI passes an HTTPS client
//! ([`RemoteResolver`], feature `http-client`); a wallet passes its Nym-routed
//! POST. Nothing a resolver returns is used as an answer without comparison.

use std::future::Future;

use serde::Deserialize;
use serde_json::{json, Value};
use thiserror::Error;

use crate::local::Record;

/// Page size for the full name list (the resolver caps pages at 500).
pub const PAGE: usize = 500;

/// Upper bound on pages fetched, so a hostile resolver cannot loop us.
const MAX_PAGES: usize = 200;

/// Errors talking to a resolver.
#[derive(Debug, Error)]
pub enum RemoteError {
    /// Transport failure or timeout (the resolver is unreachable).
    #[error("resolver unreachable: {0}")]
    Unreachable(String),
    /// The resolver answered something that is not the expected JSON-RPC.
    #[error("resolver answered malformed data: {0}")]
    Malformed(String),
    /// The resolver returned a JSON-RPC error object.
    #[error("resolver error: {0}")]
    Rpc(String),
}

/// What a resolver says about itself.
#[derive(Debug, Clone, Deserialize)]
pub struct RemoteStatus {
    /// Height the resolver claims to have indexed.
    pub synced_height: Option<u64>,
    /// Whether the resolver claims to be at the tip.
    pub synced: Option<bool>,
    /// Registry viewing key the resolver claims to index.
    pub viewing_key: Option<String>,
}

/// Everything one resolver serves, fetched in one go.
///
/// Downloading the whole list means the resolver never learns which name the
/// user is looking up.
#[derive(Debug, Clone)]
pub struct RemoteSnapshot {
    /// Endpoint it came from.
    pub url: String,
    /// Its `status`.
    pub status: RemoteStatus,
    /// Its full name list.
    pub records: Vec<Record>,
}

#[derive(Debug, Clone, Deserialize)]
struct WireRecord {
    name: String,
    address: String,
    txid: String,
    height: u64,
    last_action: String,
    expires_at: String,
}

impl From<WireRecord> for Record {
    fn from(w: WireRecord) -> Self {
        Record {
            name: w.name,
            address: w.address,
            txid: w.txid,
            height: u32::try_from(w.height).unwrap_or(u32::MAX),
            last_action: w.last_action,
            expires_at: w.expires_at,
        }
    }
}

/// JSON-RPC request body for `method`.
pub fn request_body(method: &str, params: Option<Value>) -> Vec<u8> {
    let mut body = json!({"jsonrpc": "2.0", "id": 1, "method": method});
    if let Some(p) = params {
        body["params"] = p;
    }
    body.to_string().into_bytes()
}

fn result_of(bytes: &[u8]) -> Result<Value, RemoteError> {
    let v: Value =
        serde_json::from_slice(bytes).map_err(|e| RemoteError::Malformed(e.to_string()))?;
    if let Some(err) = v.get("error") {
        return Err(RemoteError::Rpc(err.to_string()));
    }
    v.get("result")
        .cloned()
        .ok_or_else(|| RemoteError::Malformed("no result field".into()))
}

/// Decodes a `status` response body.
pub fn parse_status(bytes: &[u8]) -> Result<RemoteStatus, RemoteError> {
    serde_json::from_value(result_of(bytes)?).map_err(|e| RemoteError::Malformed(e.to_string()))
}

/// Decodes one `resolve ["", limit, offset]` page.
pub fn parse_page(bytes: &[u8]) -> Result<Vec<Record>, RemoteError> {
    let page: Vec<WireRecord> = serde_json::from_value(result_of(bytes)?)
        .map_err(|e| RemoteError::Malformed(e.to_string()))?;
    Ok(page.into_iter().map(Record::from).collect())
}

/// Fetches `status` and the full list from `url` through `post`.
pub async fn snapshot_with<F, Fut>(url: &str, post: F) -> Result<RemoteSnapshot, RemoteError>
where
    F: Fn(Vec<u8>) -> Fut,
    Fut: Future<Output = Result<Vec<u8>, RemoteError>>,
{
    let status = parse_status(&post(request_body("status", None)).await?)?;
    let mut records = Vec::new();
    for page_no in 0..MAX_PAGES {
        let params = json!(["", PAGE, page_no * PAGE]);
        let page = parse_page(&post(request_body("resolve", Some(params))).await?)?;
        let last = page.len() < PAGE;
        records.extend(page);
        if last {
            return Ok(RemoteSnapshot {
                url: url.to_string(),
                status,
                records,
            });
        }
    }
    Err(RemoteError::Malformed(format!(
        "more than {MAX_PAGES} pages"
    )))
}

/// Plain-HTTPS resolver client for the CLI and tests.
#[cfg(feature = "http-client")]
#[derive(Debug, Clone)]
pub struct RemoteResolver {
    url: String,
    http: reqwest::Client,
}

#[cfg(feature = "http-client")]
impl RemoteResolver {
    /// A client for `url` with a per-request timeout.
    pub fn new(url: impl Into<String>, timeout: std::time::Duration) -> Self {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .user_agent("zns-verifier/0.1")
            .build()
            .expect("static client config");
        Self {
            url: url.into(),
            http,
        }
    }

    /// The endpoint URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    async fn post(&self, body: Vec<u8>) -> Result<Vec<u8>, RemoteError> {
        let resp = self
            .http
            .post(&self.url)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|e| RemoteError::Unreachable(e.to_string()))?;
        if resp.status().is_server_error() {
            return Err(RemoteError::Unreachable(format!("HTTP {}", resp.status())));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| RemoteError::Unreachable(e.to_string()))
    }

    /// `status` only.
    pub async fn status(&self) -> Result<RemoteStatus, RemoteError> {
        parse_status(&self.post(request_body("status", None)).await?)
    }

    /// Every registration the resolver serves.
    pub async fn all_names(&self) -> Result<Vec<Record>, RemoteError> {
        Ok(self.snapshot().await?.records)
    }

    /// `status` and the full list.
    pub async fn snapshot(&self) -> Result<RemoteSnapshot, RemoteError> {
        snapshot_with(&self.url, |body| self.post(body)).await
    }
}
