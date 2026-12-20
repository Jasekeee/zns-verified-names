//! Cross-check the chain-derived registry against other lightwalletd servers.
//!
//! The registry is synced from one lightwalletd server. seer-sync checks that
//! blocks link (`prev_hash`) and that note-tree sizes add up, not proof of
//! work or tree roots, and the registry's viewing key is public, so a
//! malicious server could feed a fabricated Name Note.
//!
//! With `--cross-check`, after the sync every Name Note transaction the
//! registry holds is fetched from each named server and must:
//! - exist there, mined at the same height the registry recorded;
//! - contain every note commitment (`cmx`) the registry took from it;
//! - be byte-identical on every server;
//!
//! and every server must report the same block hash as the registry at the
//! height it is verified to. Anything else is a refusal.
//!
//! What this does not catch: a server that hides a real, newer Name Note
//! (the registry then answers with an older record), and servers that all lie
//! the same way. It is only as independent as the operators of the servers.

use std::collections::BTreeMap;
use std::time::Duration;

use seer_sync::proto::compact_tx_streamer_client::CompactTxStreamerClient;
use seer_sync::proto::{BlockId, TxFilter};
use serde::Serialize;
use tonic::transport::{Channel, ClientTlsConfig, Endpoint};
use zcash_protocol::TxId;

/// One Name Note transaction as the registry recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteTx {
    /// Transaction id (internal byte order).
    pub txid: [u8; 32],
    /// Height the registry saw it mined at.
    pub height: u32,
    /// Note commitments the registry admitted from it.
    pub cmxs: Vec<[u8; 32]>,
}

/// A raw transaction and the height it was mined at, or why it is missing.
pub type TxAnswer = Result<(Vec<u8>, u64), String>;

/// What one server answered.
#[derive(Debug, Clone, Default)]
pub struct ServerAnswer {
    /// Server URL.
    pub server: String,
    /// Block hash at the registry's verified height, or why it is missing.
    pub block_hash: Option<Result<[u8; 32], String>>,
    /// Raw transaction and mined height per txid, or why it is missing.
    pub txs: BTreeMap<[u8; 32], TxAnswer>,
}

/// One disagreement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// Server that disagrees ("" when servers disagree with each other).
    pub server: String,
    /// What is wrong.
    pub what: String,
}

/// Result of a cross-check.
#[derive(Debug, Clone, Serialize)]
pub struct CrossCheckReport {
    /// Registry height that was checked.
    pub height: u32,
    /// Registry block hash at that height (display order, as explorers show it).
    pub block_hash: String,
    /// Servers asked.
    pub servers: Vec<String>,
    /// Name Note transactions compared on every server.
    pub transactions: usize,
    /// True when every server agrees with the registry on everything.
    pub agrees: bool,
    /// Every disagreement found.
    pub problems: Vec<Problem>,
}

fn display_hash(h: &[u8; 32]) -> String {
    let mut r = *h;
    r.reverse();
    hex::encode(r)
}

fn contains(haystack: &[u8], needle: &[u8; 32]) -> bool {
    haystack.windows(32).any(|w| w == needle)
}

/// Compares the servers' answers with the registry. Pure, for tests.
pub fn compare(
    height: u32,
    hash: &[u8; 32],
    txs: &[NoteTx],
    answers: &[ServerAnswer],
) -> CrossCheckReport {
    let mut problems = Vec::new();
    for a in answers {
        let p = |what: String| Problem {
            server: a.server.clone(),
            what,
        };
        match &a.block_hash {
            Some(Ok(h)) if h == hash => {}
            Some(Ok(h)) => problems.push(p(format!(
                "block {height}: hash {} differs from the registry's {}",
                display_hash(h),
                display_hash(hash)
            ))),
            Some(Err(e)) => problems.push(p(format!("block {height}: {e}"))),
            None => problems.push(p(format!("block {height}: not asked"))),
        }
        for t in txs {
            let id = TxId::from_bytes(t.txid);
            match a.txs.get(&t.txid) {
                None => problems.push(p(format!("tx {id}: not asked"))),
                Some(Err(e)) => problems.push(p(format!("tx {id}: {e}"))),
                Some(Ok((raw, h))) => {
                    if *h != u64::from(t.height) {
                        problems.push(p(format!(
                            "tx {id}: mined at {h}, the registry saw it at {}",
                            t.height
                        )));
                    }
                    if let Some(c) = t.cmxs.iter().find(|c| !contains(raw, c)) {
                        problems.push(p(format!(
                            "tx {id}: does not contain the note commitment {}",
                            hex::encode(c)
                        )));
                    }
                }
            }
        }
    }
    // Byte-identical across servers.
    if let Some((first, rest)) = answers.split_first() {
        for t in txs {
            if let Some(Ok((raw0, _))) = first.txs.get(&t.txid) {
                for b in rest {
                    if let Some(Ok((raw, _))) = b.txs.get(&t.txid) {
                        if raw != raw0 {
                            problems.push(Problem {
                                server: String::new(),
                                what: format!(
                                    "tx {}: {} and {} serve different bytes",
                                    TxId::from_bytes(t.txid),
                                    first.server,
                                    b.server
                                ),
                            });
                        }
                    }
                }
            }
        }
    }
    CrossCheckReport {
        height,
        block_hash: display_hash(hash),
        servers: answers.iter().map(|a| a.server.clone()).collect(),
        transactions: txs.len(),
        agrees: problems.is_empty(),
        problems,
    }
}

const PER_REQUEST: Duration = Duration::from_secs(30);
const PARALLEL: usize = 16;

async fn connect(url: &str) -> Result<CompactTxStreamerClient<Channel>, String> {
    let mut ep = Endpoint::from_shared(url.to_string())
        .map_err(|e| format!("bad URL: {e}"))?
        .connect_timeout(PER_REQUEST)
        .timeout(PER_REQUEST);
    if url.starts_with("https://") {
        ep = ep
            .tls_config(ClientTlsConfig::new().with_webpki_roots())
            .map_err(|e| format!("TLS: {e}"))?;
    }
    let ch = ep.connect().await.map_err(|e| format!("connect: {e}"))?;
    Ok(CompactTxStreamerClient::new(ch))
}

/// Asks one server for the block hash at `height` and every transaction.
pub async fn ask(url: &str, height: u32, txs: &[NoteTx]) -> ServerAnswer {
    let mut ans = ServerAnswer {
        server: url.to_string(),
        ..Default::default()
    };
    let client = match connect(url).await {
        Ok(c) => c,
        Err(e) => {
            ans.block_hash = Some(Err(e.clone()));
            for t in txs {
                ans.txs.insert(t.txid, Err(e.clone()));
            }
            return ans;
        }
    };
    let mut c = client.clone();
    ans.block_hash = Some(
        c.get_block(BlockId {
            height: u64::from(height),
            hash: Vec::new(),
        })
        .await
        .map_err(|s| format!("GetBlock: {}", s.message()))
        .and_then(|r| {
            <[u8; 32]>::try_from(r.into_inner().hash.as_slice())
                .map_err(|_| "GetBlock: hash is not 32 bytes".to_string())
        }),
    );
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(PARALLEL));
    let mut set = tokio::task::JoinSet::new();
    for t in txs {
        let mut c = client.clone();
        let txid = t.txid;
        let sem = sem.clone();
        set.spawn(async move {
            let _permit = sem.acquire_owned().await;
            let r = c
                .get_transaction(TxFilter {
                    block: None,
                    index: 0,
                    hash: txid.to_vec(),
                })
                .await
                .map(|r| {
                    let r = r.into_inner();
                    (r.data, r.height)
                })
                .map_err(|s| format!("GetTransaction: {}", s.message()));
            (txid, r)
        });
    }
    while let Some(j) = set.join_next().await {
        if let Ok((txid, r)) = j {
            ans.txs.insert(txid, r);
        }
    }
    ans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tx(n: u8, height: u32) -> (NoteTx, Vec<u8>) {
        let cmx = [n; 32];
        let mut raw = vec![0xAA; 40];
        raw.extend_from_slice(&cmx);
        raw.extend_from_slice(&[0xBB; 10]);
        (
            NoteTx {
                txid: [n.wrapping_add(100); 32],
                height,
                cmxs: vec![cmx],
            },
            raw,
        )
    }

    fn honest(server: &str, hash: [u8; 32], txs: &[(NoteTx, Vec<u8>)]) -> ServerAnswer {
        ServerAnswer {
            server: server.into(),
            block_hash: Some(Ok(hash)),
            txs: txs
                .iter()
                .map(|(t, raw)| (t.txid, Ok((raw.clone(), u64::from(t.height)))))
                .collect(),
        }
    }

    #[test]
    fn two_honest_servers_agree() {
        let txs = [tx(1, 10), tx(2, 20)];
        let notes: Vec<_> = txs.iter().map(|t| t.0.clone()).collect();
        let r = compare(
            30,
            &[7; 32],
            &notes,
            &[honest("a", [7; 32], &txs), honest("b", [7; 32], &txs)],
        );
        assert!(r.agrees, "{:?}", r.problems);
        assert_eq!(r.transactions, 2);
    }

    #[test]
    fn a_fabricated_name_note_is_caught() {
        // The registry holds a Name Note that only the syncing server had:
        // an honest second server does not know the transaction.
        let txs = [tx(1, 10), tx(2, 20)];
        let notes: Vec<_> = txs.iter().map(|t| t.0.clone()).collect();
        let mut b = honest("b", [7; 32], &txs[..1]);
        b.txs
            .insert(txs[1].0.txid, Err("GetTransaction: not found".into()));
        let r = compare(30, &[7; 32], &notes, &[honest("a", [7; 32], &txs), b]);
        assert!(!r.agrees);
        assert!(r
            .problems
            .iter()
            .any(|p| p.server == "b" && p.what.contains("not found")));
    }

    #[test]
    fn other_chain_wrong_height_missing_commitment_and_different_bytes_are_caught() {
        let txs = [tx(1, 10)];
        let notes: Vec<_> = txs.iter().map(|t| t.0.clone()).collect();
        // Different block hash at the verified height.
        let r = compare(30, &[7; 32], &notes, &[honest("a", [8; 32], &txs)]);
        assert!(!r.agrees && r.problems[0].what.contains("differs"));
        // Mined at another height.
        let mut a = honest("a", [7; 32], &txs);
        a.txs.insert(txs[0].0.txid, Ok((txs[0].1.clone(), 11)));
        assert!(compare(30, &[7; 32], &notes, &[a]).problems[0]
            .what
            .contains("mined at 11"));
        // Same txid, but the transaction does not carry the admitted note.
        let mut a = honest("a", [7; 32], &txs);
        a.txs.insert(txs[0].0.txid, Ok((vec![0; 80], 10)));
        assert!(compare(30, &[7; 32], &notes, &[a]).problems[0]
            .what
            .contains("note commitment"));
        // Two servers serve different bytes for the same txid.
        let mut b = honest("b", [7; 32], &txs);
        let mut raw = txs[0].1.clone();
        raw.push(0);
        b.txs.insert(txs[0].0.txid, Ok((raw, 10)));
        let r = compare(30, &[7; 32], &notes, &[honest("a", [7; 32], &txs), b]);
        assert!(r
            .problems
            .iter()
            .any(|p| p.what.contains("different bytes")));
    }
}
