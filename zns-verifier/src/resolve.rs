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
use crate::remote::{RemoteError, RemoteResolver};

/// A verified answer.
#[derive(Debug, Clone, Serialize)]
pub struct Resolution {
    /// The chain-backed registration.
    pub record: Record,
    /// Height the local registry was verified to when answering.
    pub verified_at_height: u32,
    /// `Some(true)` when a resolver was consulted and agreed; `None` when no
    /// resolver was consulted or it was unreachable (the chain answer stands).
    pub resolver_agrees: Option<bool>,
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
    #[error("{name} is not registered (verified up to block {verified_at_height})")]
    NotRegistered {
        /// Normalized name.
        name: String,
        /// Local verified height.
        verified_at_height: u32,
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
        chain: Option<Record>,
        /// Resolver answer, if any.
        resolver: Option<Record>,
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
/// With `cross_check`, the resolver's full list is fetched and compared:
/// a wrong registry key or any disagreement on this name is a refusal; an
/// unreachable resolver is not (the chain answer does not depend on it).
pub async fn resolve(
    local: &LocalRegistry,
    input: &str,
    cross_check: Option<&RemoteResolver>,
) -> Result<Resolution, ResolveError> {
    let name = normalize(input)?;
    let verified_at_height = local.synced_height()?.ok_or(ResolveError::NotSynced)?;
    let chain = local.get(&name)?;

    let mut resolver_agrees = None;
    if let Some(remote) = cross_check {
        match cross_check_one(local, remote, &name, chain.as_ref()).await {
            Ok(agrees) => resolver_agrees = Some(agrees),
            Err(CrossCheck::Unreachable(_)) => {}
            Err(CrossCheck::KeyMismatch) => {
                return Err(ResolveError::ResolverKeyMismatch { url: remote.url().to_string() })
            }
            Err(CrossCheck::Disagrees(fields, served)) => {
                return Err(ResolveError::ResolverDisagrees {
                    name,
                    fields,
                    chain,
                    resolver: served,
                })
            }
        }
    }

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

    match chain {
        Some(record) => Ok(Resolution { record, verified_at_height, resolver_agrees }),
        None => Err(ResolveError::NotRegistered { name, verified_at_height }),
    }
}

enum CrossCheck {
    Unreachable(#[allow(dead_code)] RemoteError),
    KeyMismatch,
    Disagrees(Vec<&'static str>, Option<Record>),
}

async fn cross_check_one(
    local: &LocalRegistry,
    remote: &RemoteResolver,
    name: &str,
    chain: Option<&Record>,
) -> Result<bool, CrossCheck> {
    let status = remote.status().await.map_err(CrossCheck::Unreachable)?;
    if status.viewing_key.as_deref() != Some(local.network().registry_ufvk) {
        return Err(CrossCheck::KeyMismatch);
    }
    let served = remote
        .all_names()
        .await
        .map_err(CrossCheck::Unreachable)?
        .into_iter()
        .find(|r| r.name == name);
    match (chain, served) {
        (None, None) => Ok(true),
        (Some(c), Some(s)) => {
            let fields = differing_fields(c, &s);
            if fields.is_empty() {
                Ok(true)
            } else {
                Err(CrossCheck::Disagrees(fields, Some(s)))
            }
        }
        (_, served) => Err(CrossCheck::Disagrees(vec!["missing"], served)),
    }
}
