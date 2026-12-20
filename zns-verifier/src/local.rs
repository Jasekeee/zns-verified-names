//! The local, chain-derived name registry.
//!
//! Sync reads compact blocks and full transactions from lightwalletd through
//! seer-sync, trial-decrypts outputs to the registry with the pinned registry
//! UFVK, and admits Name Notes with the vendored zns-resolver engine. Nothing
//! here asks a ZNS resolver anything.

use std::error::Error as StdError;
use std::path::Path;
use std::time::Duration;

use seer_sync::sync::chain;
use seer_sync::sync::scan::WalletTx;
use seer_sync::{Account, Cursor, Nullifiers};
use serde::Serialize;
use thiserror::Error;
use zcash_protocol::consensus::{BlockHeight, Network, Parameters as _};
use zcash_protocol::TxId;

use crate::networks::ZnsNetwork;
use crate::registry::{core, Db, Registration};

/// Errors from the local registry.
#[derive(Debug, Error)]
pub enum LocalError {
    /// SQLite failure, including a database built for another registry.
    #[error("registry database: {0}")]
    Db(#[from] rusqlite::Error),
    /// No lightwalletd server answered.
    #[error("no lightwalletd server is reachable: {0}")]
    NoServer(String),
    /// lightwalletd answered with an error.
    #[error("lightwalletd: {0}")]
    Chain(String),
    /// The sync engine stopped with an error.
    #[error("sync engine: {0}")]
    Sync(String),
    /// Fast mode: the snapshot's last block does not link to the chain the
    /// server serves (the chain asked to rewind below the snapshot height).
    #[error("snapshot at block {0} does not connect to the chain; refusing (run a full sync)")]
    SnapshotDoesNotConnect(u32),
    /// The snapshot file is not the one the manifest names.
    #[error("snapshot {path}: sha256 {found} differs from the manifest's {expected}")]
    SnapshotHash {
        /// File.
        path: String,
        /// Digest found.
        found: String,
        /// Digest expected.
        expected: String,
    },
    /// I/O while installing a snapshot.
    #[error("snapshot: {0}")]
    SnapshotIo(String),
    /// Offline answer refused: the last sync is older than allowed.
    #[error("offline cache is stale: verified to block {height}, synced {age_secs} s ago (limit {max_age_secs} s); refusing")]
    Stale {
        /// Height of the cache.
        height: u32,
        /// Seconds since that sync finished.
        age_secs: u64,
        /// Limit.
        max_age_secs: u64,
    },
    /// Offline answer refused: this registry was never synced on this machine.
    #[error("offline cache has no recorded sync; run a sync first")]
    NeverSynced,
    /// The sync did not reach the tip in time.
    #[error("sync timed out at height {reached} (tip {tip})")]
    Timeout {
        /// Height reached.
        reached: u32,
        /// Tip that was targeted.
        tip: u32,
    },
}

/// A current registration, as the chain proves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Record {
    /// Registered name.
    pub name: String,
    /// Unified address the name is bound to.
    pub address: String,
    /// Transaction that wrote the current Name Note (explorer byte order).
    pub txid: String,
    /// Block height of that transaction.
    pub height: u32,
    /// Action of the current Name Note (`claim`, `update`, ...).
    pub last_action: String,
    /// `none` or a decimal Unix timestamp.
    pub expires_at: String,
}

impl From<Registration> for Record {
    fn from(r: Registration) -> Self {
        Record {
            name: r.name,
            address: r.ua,
            txid: TxId::from_bytes(r.txid).to_string(),
            height: r.height,
            last_action: r.last_action.as_str().to_string(),
            expires_at: r.expires_at,
        }
    }
}

/// A Name Note transaction on which the two admission checks disagree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Disputed {
    /// Name.
    pub name: String,
    /// Action of the disputed note.
    pub action: String,
    /// Block height.
    pub height: u32,
    /// Transaction id (explorer byte order).
    pub txid: String,
    /// Verdict of the zns-resolver admission engine.
    pub engine: bool,
    /// Verdict of `zns_verify::authorized_transition`.
    pub zns_verify: bool,
}

/// Result of one sync to the chain tip.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SyncOutcome {
    /// Height the registry was synced to before this run (None = fresh).
    pub from: Option<u32>,
    /// Height the registry is synced to now.
    pub to: u32,
    /// Chain tip reported by lightwalletd when the run started.
    pub tip: u32,
}

/// The chain-derived registry for one ZNS deployment.
pub struct LocalRegistry {
    net: ZnsNetwork,
    db: Db,
    /// Fast mode: the snapshot height a rewind may never go below.
    trusted_floor: Option<u32>,
}

impl LocalRegistry {
    /// Opens (or creates) the registry database at `path` for `net`.
    ///
    /// A database that was built with another viewing key or network is
    /// refused, so a stale file cannot silently stand in for this registry.
    pub fn open(net: ZnsNetwork, path: impl AsRef<Path>) -> Result<Self, LocalError> {
        let path = path.as_ref().to_string_lossy().into_owned();
        let db = Db::open(net.network, net.registry_ufvk, net.mint_birthday, &path)?;
        Ok(Self {
            net,
            db,
            trusted_floor: None,
        })
    }

    /// Fast mode. Copies `snapshot` to `path` (replacing it) after checking
    /// its sha256 against `expected_sha256`, and opens it. The registry is
    /// trusted up to the snapshot's checkpoint height N; the sync from N on
    /// refuses if block N+1 does not link to the snapshot's block N.
    pub fn open_from_snapshot(
        net: ZnsNetwork,
        snapshot: impl AsRef<Path>,
        expected_sha256: &str,
        path: impl AsRef<Path>,
    ) -> Result<(Self, u32), LocalError> {
        use sha2::{Digest, Sha256};
        let bytes =
            std::fs::read(snapshot.as_ref()).map_err(|e| LocalError::SnapshotIo(e.to_string()))?;
        let found = hex::encode(Sha256::digest(&bytes));
        if !found.eq_ignore_ascii_case(expected_sha256.trim()) {
            return Err(LocalError::SnapshotHash {
                path: snapshot.as_ref().display().to_string(),
                found,
                expected: expected_sha256.trim().to_string(),
            });
        }
        std::fs::write(path.as_ref(), &bytes).map_err(|e| LocalError::SnapshotIo(e.to_string()))?;
        let mut reg = Self::open(net, path)?;
        let floor = reg
            .synced_height()?
            .ok_or_else(|| LocalError::SnapshotIo("snapshot has no checkpoint".into()))?;
        reg.trusted_floor = Some(floor);
        Ok((reg, floor))
    }

    /// The deployment this registry belongs to.
    pub fn network(&self) -> ZnsNetwork {
        self.net
    }

    /// - writes the time and height of a finished sync
    fn record_sync(&self, height: u32) -> Result<(), LocalError> {
        let conn = self.db.lock();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS zv_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO zv_meta (key, value) VALUES ('synced_at', ?1), ('synced_height', ?2)",
            rusqlite::params![unix_now().to_string(), height.to_string()],
        )?;
        Ok(())
    }

    /// When the last sync on this machine finished: (verified height, unix seconds).
    pub fn last_sync(&self) -> Result<Option<(u32, u64)>, LocalError> {
        let conn = self.db.lock();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS zv_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        )?;
        let get = |key: &str| -> rusqlite::Result<Option<String>> {
            match conn.query_row("SELECT value FROM zv_meta WHERE key = ?1", [key], |r| {
                r.get(0)
            }) {
                Ok(v) => Ok(Some(v)),
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                Err(e) => Err(e),
            }
        };
        let (Some(at), Some(h)) = (get("synced_at")?, get("synced_height")?) else {
            return Ok(None);
        };
        Ok(at.parse().ok().zip(h.parse().ok()).map(|(at, h)| (h, at)))
    }

    /// Offline use: the cache's (height, age in seconds) if its last sync is
    /// at most `max_age` old, else a refusal.
    pub fn fresh_enough(&self, max_age: Duration) -> Result<(u32, u64), LocalError> {
        let (height, at) = self.last_sync()?.ok_or(LocalError::NeverSynced)?;
        let age_secs = unix_now().saturating_sub(at);
        if age_secs > max_age.as_secs() {
            return Err(LocalError::Stale {
                height,
                age_secs,
                max_age_secs: max_age.as_secs(),
            });
        }
        Ok((height, age_secs))
    }

    /// Height the registry has been verified up to, if any.
    pub fn synced_height(&self) -> Result<Option<u32>, LocalError> {
        let conn = self.db.lock();
        Ok(core::checkpoint(&conn)?.map(|c| u32::from(c.height)))
    }

    /// Syncs from the stored position (or the mint birthday) to the current
    /// chain tip, then stops. `max_wait` bounds the whole run.
    pub async fn sync_to_tip(&self, max_wait: Duration) -> Result<SyncOutcome, LocalError> {
        let from = self.synced_height()?;
        let mut client = chain::connect_auto(&self.net.network)
            .await
            .map_err(|e| LocalError::NoServer(e.to_string()))?;
        let (tip, _) = client
            .latest_block()
            .await
            .map_err(|e| LocalError::Chain(e.to_string()))?;
        let tip = u32::from(tip);
        drop(client);

        if from.is_some_and(|h| h >= tip) {
            return self.finish_sync(SyncOutcome {
                from,
                to: from.unwrap_or(tip),
                tip,
            });
        }

        let network: Network = self.net.network;
        let refused = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let account = RegistryAccount {
            db: self.db.clone(),
            network,
            floor: self.trusted_floor,
            refused: refused.clone(),
        };
        let deadline = tokio::time::Instant::now() + max_wait;
        let mut last_error = String::new();
        // `run` polls forever once caught up and returns only on error (for
        // example a lightwalletd stream cut mid-range). Like zns-resolver's
        // main loop, restart it: it resumes from the stored checkpoint.
        while tokio::time::Instant::now() < deadline {
            let engine = seer_sync::run(self.net.registry_ufvk, &network, &account);
            tokio::pin!(engine);
            // A lightwalletd stream can stall without an error. Restart from
            // the checkpoint when the registry has not advanced for a while.
            let mut progress = (
                self.synced_height()?.unwrap_or(0),
                tokio::time::Instant::now(),
            );
            loop {
                tokio::select! {
                    result = &mut engine => {
                        if let Some(floor) = self.trusted_floor.filter(|_| refused.load(std::sync::atomic::Ordering::SeqCst)) {
                            return Err(LocalError::SnapshotDoesNotConnect(floor));
                        }
                        last_error = match result {
                            Ok(()) => "engine stopped before the tip".to_string(),
                            Err(e) => e.to_string(),
                        };
                        tracing::warn!(error = %last_error, "sync engine stopped; resuming from checkpoint");
                        break;
                    }
                    _ = tokio::time::sleep(Duration::from_millis(500)) => {
                        let reached = self.synced_height()?.unwrap_or(0);
                        if reached != progress.0 {
                            progress = (reached, tokio::time::Instant::now());
                        } else if progress.1.elapsed() > STALL_LIMIT {
                            last_error = format!("no progress for {} s at block {reached}", STALL_LIMIT.as_secs());
                            tracing::warn!(error = %last_error, "sync stalled; resuming from checkpoint");
                            break;
                        }
                        if reached >= tip {
                            // Batches commit atomically, so stopping between them is safe.
                            return self.finish_sync(SyncOutcome { from, to: reached, tip });
                        }
                        if tokio::time::Instant::now() >= deadline {
                            return Err(LocalError::Timeout { reached, tip });
                        }
                    }
                }
            }
            let reached = self.synced_height()?.unwrap_or(0);
            if reached >= tip {
                return self.finish_sync(SyncOutcome {
                    from,
                    to: reached,
                    tip,
                });
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        let reached = self.synced_height()?.unwrap_or(0);
        if last_error.is_empty() {
            Err(LocalError::Timeout { reached, tip })
        } else {
            Err(LocalError::Sync(format!(
                "{last_error} (reached {reached}, tip {tip})"
            )))
        }
    }

    fn finish_sync(&self, out: SyncOutcome) -> Result<SyncOutcome, LocalError> {
        self.record_sync(out.to)?;
        Ok(out)
    }

    /// How many Name Note transactions were judged by both checks, and the
    /// ones where they disagree.
    pub fn second_opinion(&self) -> Result<(u64, Vec<Disputed>), LocalError> {
        let conn = self.db.lock();
        let (checked, rows) = core::verdict_summary(&conn)?;
        Ok((
            checked,
            rows.into_iter()
                .map(
                    |(name, action, height, engine, zns_verify, txid)| Disputed {
                        name,
                        action,
                        height,
                        txid: TxId::from_bytes(txid).to_string(),
                        engine,
                        zns_verify,
                    },
                )
                .collect(),
        ))
    }

    /// The sync checkpoint: height and block hash (internal byte order).
    pub fn checkpoint(&self) -> Result<Option<(u32, [u8; 32])>, LocalError> {
        let conn = self.db.lock();
        let row: (Option<u32>, Option<Vec<u8>>) = conn.query_row(
            "SELECT sync_height, sync_hash FROM registry_account WHERE id = 0",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(match row {
            (Some(h), Some(hash)) => <[u8; 32]>::try_from(hash.as_slice()).ok().map(|x| (h, x)),
            _ => None,
        })
    }

    /// Every Name Note transaction the registry admitted, with its height and
    /// the note commitments taken from it (for `--cross-check`).
    pub fn name_note_txs(&self) -> Result<Vec<crate::crosscheck::NoteTx>, LocalError> {
        let conn = self.db.lock();
        let mut stmt =
            conn.prepare("SELECT txid, height, cmx FROM name_events ORDER BY height, txid")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, Vec<u8>>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, Option<Vec<u8>>>(2)?,
            ))
        })?;
        let mut out: Vec<crate::crosscheck::NoteTx> = Vec::new();
        for row in rows {
            let (txid, height, cmx) = row?;
            let Ok(txid) = <[u8; 32]>::try_from(txid.as_slice()) else {
                continue;
            };
            let cmx = cmx.and_then(|c| <[u8; 32]>::try_from(c.as_slice()).ok());
            match out.last_mut() {
                Some(last) if last.txid == txid => last.cmxs.extend(cmx),
                _ => out.push(crate::crosscheck::NoteTx {
                    txid,
                    height,
                    cmxs: cmx.into_iter().collect(),
                }),
            }
        }
        Ok(out)
    }

    /// Height of the latest claim of `name`: the start of its current
    /// ownership (updates and sales keep it).
    pub fn claim_height(&self, name: &str) -> Result<Option<u32>, LocalError> {
        let conn = self.db.lock();
        Ok(conn.query_row(
            "SELECT MAX(height) FROM name_events WHERE name = ?1 AND action = 'claim'",
            rusqlite::params![name],
            |r| r.get::<_, Option<u32>>(0),
        )?)
    }

    /// Every current registration, ordered by name.
    pub fn all(&self) -> Result<Vec<Record>, LocalError> {
        let conn = self.db.lock();
        let mut v: Vec<Record> = core::all_registrations(&conn)?
            .into_iter()
            .map(Record::from)
            .collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(v)
    }

    /// The registration of an exact (already normalized) name.
    pub fn get(&self, name: &str) -> Result<Option<Record>, LocalError> {
        let conn = self.db.lock();
        Ok(core::resolve_by_name(&conn, name)?.map(Record::from))
    }

    /// Names currently bound to a unified address (reverse lookup).
    pub fn by_address(&self, ua: &str) -> Result<Vec<Record>, LocalError> {
        let conn = self.db.lock();
        let (rows, _) = core::registrations_by_ua(&conn, ua, 500, 0)?;
        Ok(rows.into_iter().map(Record::from).collect())
    }
}

/// How long a sync may go without committing a batch before it is restarted.
const STALL_LIMIT: Duration = Duration::from_secs(45);

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// seer-sync account adapter. Same shape as zns-resolver's `sync::Registry`
/// (src/sync.rs @ b5a1ccb), without the RPC server and the tip publisher.
struct RegistryAccount {
    db: Db,
    network: Network,
    floor: Option<u32>,
    refused: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

type DynErr = Box<dyn StdError + Send + Sync>;

impl Account for RegistryAccount {
    fn checkpoint(&self) -> Result<Option<Cursor>, DynErr> {
        let conn = self.db.lock();
        Ok(core::checkpoint(&conn)?)
    }

    fn birthday(&self) -> Result<BlockHeight, DynErr> {
        let conn = self.db.lock();
        Ok(core::birthday(&conn)?)
    }

    fn nullifiers(&self) -> Result<Nullifiers, DynErr> {
        let conn = self.db.lock();
        Ok(core::nullifiers(&conn)?)
    }

    fn rewind(&self, to: Cursor) -> Result<(), DynErr> {
        // Fast mode: seer-sync rewinds when block N+1 does not link to the
        // stored block N. Below the snapshot height that means the snapshot
        // is not on this chain; refuse instead of silently re-deriving.
        if let Some(floor) = self.floor.filter(|f| u32::from(to.height) < *f) {
            self.refused
                .store(true, std::sync::atomic::Ordering::SeqCst);
            return Err(format!("snapshot at block {floor} does not connect to the chain").into());
        }
        let conn = self.db.lock();
        core::rewind(&conn, to)?;
        Ok(())
    }

    fn apply_transactions(&self, at: Cursor, transactions: &[WalletTx]) -> Result<(), DynErr> {
        let (birthday, facts) = {
            let conn = self.db.lock();
            (core::birthday(&conn)?, core::lineage_facts(&conn)?)
        };
        let lineage = core::fold_lineage(u32::from(birthday), facts);
        let conn = self.db.lock();
        core::apply_batch(
            &conn,
            at,
            transactions,
            lineage,
            self.network.network_type(),
        )?;
        Ok(())
    }
}

#[cfg(any(test, feature = "test-fixtures"))]
impl LocalRegistry {
    /// Test helper: a registry whose `names` table holds exactly `records`,
    /// marked synced to `height`. Bypasses the chain; for audit/resolve tests.
    pub fn with_records_for_test(
        net: ZnsNetwork,
        path: &Path,
        records: &[Record],
        height: u32,
    ) -> Self {
        let reg = Self::open(net, path).expect("open");
        {
            let conn = reg.db.lock();
            for r in records {
                let txid = TxId::from_hex(&r.txid).expect("txid hex");
                conn.execute(
                    "INSERT INTO names (name, height, action, ua, expires_at, prev, cmx, nullifier,
                                        txid, tx_index, action_index, memo)
                     VALUES (?1, ?2, ?3, ?4, ?5, zeroblob(32), zeroblob(32), zeroblob(32),
                             ?6, 0, 0, ?7)",
                    rusqlite::params![
                        r.name,
                        r.height,
                        r.last_action,
                        r.address,
                        r.expires_at,
                        txid.as_ref().to_vec(),
                        test_memo(r),
                    ],
                )
                .expect("insert");
            }
            conn.execute(
                "UPDATE registry_account SET sync_height = ?1, sync_hash = zeroblob(32) WHERE id = 0",
                rusqlite::params![height],
            )
            .expect("checkpoint");
        }
        reg
    }
}

#[cfg(any(test, feature = "test-fixtures"))]
impl LocalRegistry {
    /// Test helper: a claim event for `name` at `height`.
    pub fn add_claim_event_for_test(&self, name: &str, height: u32) {
        let conn = self.db.lock();
        conn.execute(
            "INSERT INTO name_events (name, height, action, ua, expires_at, prev, cmx, nullifier,
                                      txid, tx_index, action_index, memo)
             VALUES (?1, ?2, 'claim', '', 'none', zeroblob(32), zeroblob(32), zeroblob(32),
                     randomblob(32), 0, 0, zeroblob(512))",
            rusqlite::params![name, height],
        )
        .expect("insert event");
    }
}

#[cfg(test)]
impl LocalRegistry {
    /// Test helper: pretends the last sync finished `ago_secs` seconds ago.
    pub(crate) fn set_last_sync_for_test(&self, height: u32, ago_secs: u64) {
        self.record_sync(height).expect("record");
        let conn = self.db.lock();
        conn.execute(
            "UPDATE zv_meta SET value = ?1 WHERE key = 'synced_at'",
            rusqlite::params![(unix_now() - ago_secs).to_string()],
        )
        .expect("backdate");
    }

    /// Test helper: records a disagreement for `txid` (explorer order).
    pub(crate) fn mark_disputed_for_test(&self, name: &str, txid_hex: &str, height: u32) {
        let conn = self.db.lock();
        core::ensure_verdict_table(&conn).expect("table");
        let txid = TxId::from_hex(txid_hex).expect("txid hex");
        conn.execute(
            "INSERT INTO transition_checks (txid, name, action, height, engine, zns_verify)
             VALUES (?1, ?2, 'update', ?3, 1, 0)",
            rusqlite::params![txid.as_ref().to_vec(), name, height],
        )
        .expect("insert");
    }
}

/// A 512-byte memo carrying the Name Note text, as the registry stores it.
#[cfg(any(test, feature = "test-fixtures"))]
fn test_memo(r: &Record) -> Vec<u8> {
    let text = format!(
        "ZNS:{}:{}:{}:{}:{}",
        r.last_action,
        r.name,
        r.address,
        r.expires_at,
        if r.last_action == "claim" {
            "0".repeat(64)
        } else {
            "1".repeat(64)
        }
    );
    let mut m = text.into_bytes();
    m.resize(512, 0);
    m
}
