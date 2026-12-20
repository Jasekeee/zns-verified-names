//! Compare a resolver's full name list with the chain-derived registry.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::local::{LocalError, LocalRegistry, Record};
use crate::remote::RemoteSnapshot;

/// The verdict for one name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum EntryStatus {
    /// Resolver and chain agree on every field.
    Verified,
    /// Both know the name but disagree (address, txid, height, action or expiry).
    Mismatch {
        /// Fields that differ.
        fields: Vec<&'static str>,
        /// What the chain says.
        chain: Record,
        /// What the resolver says.
        resolver: Record,
    },
    /// The resolver serves a name the chain does not back (at a height the
    /// local registry has already verified).
    NotOnChain {
        /// The unbacked record.
        resolver: Record,
    },
    /// The chain has a registration the resolver hides.
    HiddenByResolver {
        /// The hidden record.
        chain: Record,
    },
    /// The resolver's record is newer than the local sync; not yet checkable.
    AheadOfLocalSync {
        /// The record.
        resolver: Record,
    },
}

impl EntryStatus {
    /// Whether this entry is evidence of a wrong answer.
    pub fn is_alarm(&self) -> bool {
        matches!(
            self,
            EntryStatus::Mismatch { .. }
                | EntryStatus::NotOnChain { .. }
                | EntryStatus::HiddenByResolver { .. }
        )
    }
}

/// One audited name.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    /// The name.
    pub name: String,
    /// Verdict.
    #[serde(flatten)]
    pub status: EntryStatus,
}

/// Result of auditing one resolver.
#[derive(Debug, Clone, Serialize)]
pub struct AuditReport {
    /// Deployment name.
    pub network: &'static str,
    /// Resolver URL.
    pub resolver: String,
    /// Height the local registry is verified to.
    pub local_height: u32,
    /// Height the resolver claims.
    pub resolver_height: Option<u64>,
    /// Whether the resolver's `status.viewing_key` equals the pinned key.
    /// `false` is an alarm: it indexes some other registry.
    pub viewing_key_matches_pinned: bool,
    /// Name Note transactions judged by both admission checks.
    pub transitions_checked: u64,
    /// Transactions where the zns-resolver engine and
    /// `zns_verify::authorized_transition` disagree.
    pub disputed: Vec<crate::local::Disputed>,
    /// Per-name verdicts, ordered by name.
    pub entries: Vec<Entry>,
}

impl AuditReport {
    /// Number of entries with each verdict: (verified, alarms, pending).
    pub fn counts(&self) -> (usize, usize, usize) {
        let verified = self
            .entries
            .iter()
            .filter(|e| e.status == EntryStatus::Verified)
            .count();
        let alarms = self.entries.iter().filter(|e| e.status.is_alarm()).count();
        (verified, alarms, self.entries.len() - verified - alarms)
    }

    /// True when the resolver is consistent with the chain.
    pub fn is_clean(&self) -> bool {
        self.viewing_key_matches_pinned && self.counts().1 == 0
    }
}

/// Audit errors.
#[derive(Debug, thiserror::Error)]
pub enum AuditError {
    /// The local registry has never been synced.
    #[error("the local registry has not been synced yet")]
    NotSynced,
    /// Local registry failure.
    #[error(transparent)]
    Local(#[from] LocalError),
}

/// Compares every record a resolver served with the local registry.
pub fn audit(local: &LocalRegistry, remote: &RemoteSnapshot) -> Result<AuditReport, AuditError> {
    let local_height = local.synced_height()?.ok_or(AuditError::NotSynced)?;
    let status = &remote.status;
    let pinned = local.network().registry_ufvk;
    let key_ok = status.viewing_key.as_deref() == Some(pinned);
    let chain: BTreeMap<String, Record> = local
        .all()?
        .into_iter()
        .map(|r| (r.name.clone(), r))
        .collect();
    let served: BTreeMap<String, Record> = remote
        .records
        .iter()
        .map(|r| (r.name.clone(), r.clone()))
        .collect();
    let entries = compare(&chain, &served, local_height);
    let (transitions_checked, disputed) = local.second_opinion()?;
    Ok(AuditReport {
        transitions_checked,
        disputed,
        network: local.network().name,
        resolver: remote.url.clone(),
        local_height,
        resolver_height: status.synced_height,
        viewing_key_matches_pinned: key_ok,
        entries,
    })
}

/// Pure comparison, exposed for tests.
pub fn compare(
    chain: &BTreeMap<String, Record>,
    served: &BTreeMap<String, Record>,
    local_height: u32,
) -> Vec<Entry> {
    let mut names: Vec<&String> = chain.keys().chain(served.keys()).collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .map(|name| {
            let status = match (chain.get(name), served.get(name)) {
                (Some(c), Some(s)) => {
                    let fields = differing_fields(c, s);
                    if fields.is_empty() {
                        EntryStatus::Verified
                    } else if s.height > local_height {
                        EntryStatus::AheadOfLocalSync {
                            resolver: s.clone(),
                        }
                    } else {
                        EntryStatus::Mismatch {
                            fields,
                            chain: c.clone(),
                            resolver: s.clone(),
                        }
                    }
                }
                (None, Some(s)) if s.height > local_height => EntryStatus::AheadOfLocalSync {
                    resolver: s.clone(),
                },
                (None, Some(s)) => EntryStatus::NotOnChain {
                    resolver: s.clone(),
                },
                (Some(c), None) => EntryStatus::HiddenByResolver { chain: c.clone() },
                (None, None) => unreachable!("name came from one of the maps"),
            };
            Entry {
                name: name.clone(),
                status,
            }
        })
        .collect()
}

/// Fields on which two records for the same name differ.
pub fn differing_fields(a: &Record, b: &Record) -> Vec<&'static str> {
    let mut f = Vec::new();
    if a.address != b.address {
        f.push("address");
    }
    if a.txid != b.txid {
        f.push("txid");
    }
    if a.height != b.height {
        f.push("height");
    }
    if a.last_action != b.last_action {
        f.push("last_action");
    }
    if a.expires_at != b.expires_at {
        f.push("expires_at");
    }
    f
}
