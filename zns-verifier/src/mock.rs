//! A tiny ZNS resolver stand-in for tests and the demo.
//!
//! It serves a fixed set of records over the resolver's JSON-RPC wire format
//! (`status`, `resolve`), in one of four modes. It is deliberately minimal
//! HTTP/1.1 (one request per connection) and is not a production server.

use std::net::SocketAddr;
use std::sync::Arc;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::local::Record;

/// Behaviour of the mock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Serves the records unchanged.
    Honest,
    /// Rebinds `target` to `evil_address`, otherwise honest.
    Evil {
        /// Name to hijack.
        target: String,
        /// Address served instead of the real one.
        evil_address: String,
    },
    /// Claims to index a different registry viewing key.
    WrongKey,
    /// Answers every request with HTTP 503.
    Down,
}

/// What the mock serves.
#[derive(Debug, Clone)]
pub struct MockState {
    /// Records as the honest resolver would serve them.
    pub records: Vec<Record>,
    /// Viewing key reported by `status` in non-`WrongKey` modes.
    pub viewing_key: String,
    /// Height reported by `status`.
    pub synced_height: u64,
    /// Mode.
    pub mode: Mode,
}

impl MockState {
    fn served_records(&self) -> Vec<Record> {
        let mut out = self.records.clone();
        if let Mode::Evil {
            target,
            evil_address,
        } = &self.mode
        {
            for r in out.iter_mut().filter(|r| &r.name == target) {
                r.address = evil_address.clone();
            }
        }
        out
    }

    fn answer(&self, req: &Value) -> Value {
        let id = req.get("id").cloned().unwrap_or(json!(1));
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let result = match method {
            "status" => json!({
                "synced_height": self.synced_height,
                "synced": true,
                "viewing_key": if self.mode == Mode::WrongKey {
                    "uviewtest1notthepinnedregistrykey".to_string()
                } else {
                    self.viewing_key.clone()
                },
            }),
            "resolve" => {
                let params = req.get("params").cloned().unwrap_or(json!([]));
                let query = params.get(0).and_then(Value::as_str).unwrap_or("");
                let served = self.served_records();
                if query.is_empty() {
                    let offset = params.get(2).and_then(Value::as_u64).unwrap_or(0) as usize;
                    let limit = params.get(1).and_then(Value::as_u64).unwrap_or(500) as usize;
                    let page: Vec<Value> =
                        served.iter().skip(offset).take(limit).map(wire).collect();
                    json!(page)
                } else {
                    served
                        .iter()
                        .find(|r| r.name == query)
                        .map(wire)
                        .unwrap_or(Value::Null)
                }
            }
            _ => {
                return json!({"jsonrpc": "2.0", "id": id,
                              "error": {"code": -32601, "message": "method not found"}})
            }
        };
        json!({"jsonrpc": "2.0", "id": id, "result": result})
    }
}

fn wire(r: &Record) -> Value {
    json!({
        "name": r.name, "address": r.address, "txid": r.txid,
        "height": r.height, "last_action": r.last_action, "expires_at": r.expires_at,
    })
}

/// Binds `addr` and serves until the task is dropped. Returns the bound address.
pub async fn serve(
    state: MockState,
    addr: SocketAddr,
) -> std::io::Result<(SocketAddr, tokio::task::JoinHandle<()>)> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    let state = Arc::new(state);
    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                continue;
            };
            let state = state.clone();
            tokio::spawn(async move {
                let Some(body) = read_request_body(&mut sock).await else {
                    return;
                };
                let (code, payload) = if state.mode == Mode::Down {
                    ("503 Service Unavailable", String::from("down"))
                } else {
                    match serde_json::from_slice::<Value>(&body) {
                        Ok(req) => ("200 OK", state.answer(&req).to_string()),
                        Err(_) => ("400 Bad Request", String::from("bad json")),
                    }
                };
                let resp = format!(
                    "HTTP/1.1 {code}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.shutdown().await;
            });
        }
    });
    Ok((local, handle))
}

async fn read_request_body(sock: &mut tokio::net::TcpStream) -> Option<Vec<u8>> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    loop {
        let n = sock.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(end) = find(&buf, b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..end]).to_ascii_lowercase();
            let len: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            if len > 1 << 20 {
                return None;
            }
            while buf.len() < end + 4 + len {
                let n = sock.read(&mut tmp).await.ok()?;
                if n == 0 {
                    return None;
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            return Some(buf[end + 4..end + 4 + len].to_vec());
        }
        if buf.len() > 1 << 20 {
            return None;
        }
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}
