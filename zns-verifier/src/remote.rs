//! Minimal JSON-RPC client for a ZNS resolver (the zcashname-sdk wire format).
//!
//! Used only to *compare* a resolver against the local registry. Nothing it
//! returns is ever used as an answer without that comparison.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};
use thiserror::Error;

use crate::local::Record;

/// Page size for the full name list (the resolver caps pages at 500).
const PAGE: usize = 500;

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

/// A resolver endpoint.
#[derive(Debug, Clone)]
pub struct RemoteResolver {
    url: String,
    http: reqwest::Client,
}

impl RemoteResolver {
    /// A client for `url` with a per-request timeout.
    pub fn new(url: impl Into<String>, timeout: Duration) -> Self {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .user_agent("zns-verifier/0.1")
            .build()
            .expect("static client config");
        Self { url: url.into(), http }
    }

    /// The endpoint URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    async fn call(&self, method: &str, params: Option<Value>) -> Result<Value, RemoteError> {
        let mut body = json!({"jsonrpc": "2.0", "id": 1, "method": method});
        if let Some(p) = params {
            body["params"] = p;
        }
        let resp = self
            .http
            .post(&self.url)
            .json(&body)
            .send()
            .await
            .map_err(|e| RemoteError::Unreachable(e.to_string()))?;
        if resp.status().is_server_error() {
            return Err(RemoteError::Unreachable(format!("HTTP {}", resp.status())));
        }
        let v: Value = resp
            .json()
            .await
            .map_err(|e| RemoteError::Malformed(e.to_string()))?;
        if let Some(err) = v.get("error") {
            return Err(RemoteError::Rpc(err.to_string()));
        }
        v.get("result")
            .cloned()
            .ok_or_else(|| RemoteError::Malformed("no result field".into()))
    }

    /// `status`.
    pub async fn status(&self) -> Result<RemoteStatus, RemoteError> {
        let v = self.call("status", None).await?;
        serde_json::from_value(v).map_err(|e| RemoteError::Malformed(e.to_string()))
    }

    /// Every registration the resolver serves (`resolve ["", limit, offset]`).
    pub async fn all_names(&self) -> Result<Vec<Record>, RemoteError> {
        let mut out = Vec::new();
        let mut offset = 0usize;
        loop {
            let v = self.call("resolve", Some(json!(["", PAGE, offset]))).await?;
            let page: Vec<WireRecord> =
                serde_json::from_value(v).map_err(|e| RemoteError::Malformed(e.to_string()))?;
            let n = page.len();
            out.extend(page.into_iter().map(Record::from));
            if n < PAGE {
                return Ok(out);
            }
            offset += PAGE;
        }
    }
}
