//! Fail-closed name resolution.
//!
//! The answer always comes from the chain-derived registry. An optional
//! resolver is consulted only as a cross-check, by downloading its full list
//! (so the name being looked up is never sent). Any disagreement is a refusal.

use serde::Serialize;
use thiserror::Error;

use crate::audit::differing_fields;
use crate::local::{LocalError, LocalRegistry, Record};
use crate::name::{normalize, NameError};
use crate::remote::RemoteSnapshot;

/// A verified answer.
#[derive(Debug, Clone, Serialize)]
pub struct Resolution {
    /// The chain-backed registration.
    pub record: Record,
    /// Height the local registry was verified to when answering.
    pub verified_at_height: u32,
    /// `Some(true)` when a resolver snapshot was compared and agreed; `None`
    /// when none was given (for example the resolver was unreachable: the
    /// chain answer does not depend on it).
    pub resolver_agrees: Option<bool>,
    /// Other registered names that could be mistaken for this one and are
    /// bound to a different address.
    pub lookalikes: Vec<crate::similar::Lookalike>,
    /// Height of the claim that started the current ownership, when known.
    pub claimed_at: Option<u32>,
}

impl Resolution {
    /// Lookalikes claimed before this name: the pattern of a squat on an
    /// existing name. A wallet should not send to this name on its own say.
    pub fn shadowed_by_older(&self) -> Vec<&crate::similar::Lookalike> {
        self.lookalikes
            .iter()
            .filter(|l| matches!((l.claimed_at, self.claimed_at), (Some(theirs), Some(ours)) if theirs < ours))
            .collect()
    }
}

/// Why no address is returned.
#[derive(Debug, Error)]
pub enum ResolveError {
    /// The input is not a valid name.
    #[error("invalid name: {0}")]
    InvalidName(#[from] NameError),
    /// The local registry has never been synced; nothing is verified.
    #[error("the local registry has not been synced; refusing to answer")]
    NotSynced,
    /// The chain has no live registration for this name.
    #[error(
        "{name} is not registered (verified up to block {verified_at_height}){}",
        did_you_mean_text(did_you_mean)
    )]
    NotRegistered {
        /// Normalized name.
        name: String,
        /// Local verified height.
        verified_at_height: u32,
        /// Registered names it could be a misspelling of.
        did_you_mean: Vec<crate::similar::Lookalike>,
    },
    /// The resolver indexes a different registry key than the pinned one.
    #[error("resolver {url} indexes a different registry viewing key than the pinned one")]
    ResolverKeyMismatch {
        /// Resolver URL.
        url: String,
    },
    /// The resolver's answer is not what the chain says.
    #[error("resolver disagrees with the chain for {name} ({fields:?}); refusing")]
    ResolverDisagrees {
        /// Normalized name.
        name: String,
        /// Fields that differ (`["missing"]` if one side lacks the name).
        fields: Vec<&'static str>,
        /// Chain answer, if any.
        chain: Option<Box<Record>>,
        /// Resolver answer, if any.
        resolver: Option<Box<Record>>,
    },
    /// The two admission checks disagree on the transaction behind the
    /// current record, so the record is not sent to.
    #[error("{name}: the two admission checks disagree on tx {txid} (engine {engine}, zns-verify {zns_verify}); refusing")]
    Disputed {
        /// Normalized name.
        name: String,
        /// Disputed transaction.
        txid: String,
        /// Engine verdict.
        engine: bool,
        /// zns-verify verdict.
        zns_verify: bool,
    },
    /// Local registry failure.
    #[error(transparent)]
    Local(#[from] LocalError),
}

/// Resolves `input` against the verified local registry.
///
/// With `cross_check`, a resolver's full list is compared: a wrong registry
/// key or any disagreement on this name is a refusal.
pub fn resolve(
    local: &LocalRegistry,
    input: &str,
    cross_check: Option<&RemoteSnapshot>,
) -> Result<Resolution, ResolveError> {
    let name = normalize(input)?;
    let verified_at_height = local.synced_height()?.ok_or(ResolveError::NotSynced)?;
    let chain = local.get(&name)?;

    let resolver_agrees = match cross_check {
        None => None,
        Some(snap) => {
            if snap.status.viewing_key.as_deref() != Some(local.network().registry_ufvk) {
                return Err(ResolveError::ResolverKeyMismatch {
                    url: snap.url.clone(),
                });
            }
            let served = snap.records.iter().find(|r| r.name == name).cloned();
            let fields = match (chain.as_ref(), served.as_ref()) {
                (None, None) => Vec::new(),
                (Some(c), Some(s)) => differing_fields(c, s),
                _ => vec!["missing"],
            };
            if !fields.is_empty() {
                return Err(ResolveError::ResolverDisagrees {
                    name,
                    fields,
                    chain: chain.map(Box::new),
                    resolver: served.map(Box::new),
                });
            }
            Some(true)
        }
    };

    if let Some(record) = &chain {
        let (_, disputed) = local.second_opinion()?;
        if let Some(d) = disputed.into_iter().find(|d| d.txid == record.txid) {
            return Err(ResolveError::Disputed {
                name,
                txid: d.txid,
                engine: d.engine,
                zns_verify: d.zns_verify,
            });
        }
    }

    let registered = local.all()?;
    match chain {
        Some(record) => {
            let mut lookalikes =
                crate::similar::lookalikes(&name, Some(&record.address), &registered);
            for l in &mut lookalikes {
                l.claimed_at = local.claim_height(&l.name)?;
            }
            Ok(Resolution {
                lookalikes,
                claimed_at: local.claim_height(&record.name)?,
                record,
                verified_at_height,
                resolver_agrees,
            })
        }
        None => Err(ResolveError::NotRegistered {
            did_you_mean: crate::similar::lookalikes(&name, None, &registered),
            name,
            verified_at_height,
        }),
    }
}

impl Resolution {
    /// Whether a wallet may pay this name without asking the user: verified
    /// on chain and not a lookalike of an older name bound elsewhere.
    pub fn safe_to_pay(&self) -> bool {
        self.shadowed_by_older().is_empty()
    }

    /// Machine-readable answer for programs that call the CLI:
    /// `{"ok": true, "safe_to_pay": ..., "address": ..., ...}`.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "ok": true,
            "safe_to_pay": self.safe_to_pay(),
            "name": self.record.name,
            "address": self.record.address,
            "txid": self.record.txid,
            "height": self.record.height,
            "last_action": self.record.last_action,
            "expires_at": self.record.expires_at,
            "claimed_at": self.claimed_at,
            "verified_at_height": self.verified_at_height,
            "resolver_agrees": self.resolver_agrees,
            "lookalikes": self.lookalikes,
            "older_lookalikes": self.shadowed_by_older(),
        })
    }
}

impl ResolveError {
    /// Stable short code for programs (`not_registered`, `resolver_disagrees`, ...).
    pub fn code(&self) -> &'static str {
        match self {
            ResolveError::InvalidName(_) => "invalid_name",
            ResolveError::NotSynced => "not_synced",
            ResolveError::NotRegistered { .. } => "not_registered",
            ResolveError::ResolverKeyMismatch { .. } => "resolver_key_mismatch",
            ResolveError::ResolverDisagrees { .. } => "resolver_disagrees",
            ResolveError::Disputed { .. } => "disputed",
            ResolveError::Local(_) => "local_error",
        }
    }

    /// Machine-readable refusal: `{"ok": false, "code": ..., "message": ...}`
    /// plus the details a wallet needs to explain it.
    pub fn to_json(&self) -> serde_json::Value {
        let mut v = serde_json::json!({
            "ok": false,
            "safe_to_pay": false,
            "code": self.code(),
            "message": self.to_string(),
        });
        let extra = match self {
            ResolveError::NotRegistered {
                name,
                verified_at_height,
                did_you_mean,
            } => serde_json::json!({
                "name": name,
                "verified_at_height": verified_at_height,
                "did_you_mean": did_you_mean,
            }),
            ResolveError::ResolverKeyMismatch { url } => serde_json::json!({ "resolver": url }),
            ResolveError::ResolverDisagrees {
                name,
                fields,
                chain,
                resolver,
            } => serde_json::json!({
                "name": name,
                "fields": fields,
                "chain": chain,
                "resolver_record": resolver,
            }),
            ResolveError::Disputed {
                name,
                txid,
                engine,
                zns_verify,
            } => serde_json::json!({
                "name": name,
                "txid": txid,
                "engine_admits": engine,
                "zns_verify_admits": zns_verify,
            }),
            _ => serde_json::json!({}),
        };
        if let (Some(o), serde_json::Value::Object(e)) = (v.as_object_mut(), extra) {
            o.extend(e);
        }
        v
    }
}

fn did_you_mean_text(names: &[crate::similar::Lookalike]) -> String {
    if names.is_empty() {
        String::new()
    } else {
        let list: Vec<&str> = names.iter().map(|l| l.name.as_str()).collect();
        format!("; did you mean {}?", list.join(", "))
    }
}
