//! Reverse lookup: which names does the chain bind to an address?
//!
//! The answer comes from the chain-derived registry. A resolver's labels for
//! the same address can be compared against it (the resolver's full list is
//! fetched, so the address is never sent); a label the chain does not back is
//! a false label, a chain name the resolver leaves out is hidden.

use serde::Serialize;

use crate::local::{LocalError, LocalRegistry, Record};
use crate::remote::RemoteSnapshot;

/// A name a resolver attaches to an address that the chain does not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FalseLabel {
    /// The name the resolver shows.
    pub name: String,
    /// The address the chain binds that name to, or `None` if the name is
    /// not registered at all.
    pub chain_address: Option<String>,
}

/// Reverse lookup result.
#[derive(Debug, Clone, Serialize)]
pub struct WhoisReport {
    /// The address looked up.
    pub address: String,
    /// Names the chain binds to this address. Only these are safe to show.
    pub verified_names: Vec<Record>,
    /// Resolver that was compared, if any.
    pub resolver: Option<String>,
    /// Names the resolver attaches to this address.
    pub resolver_labels: Vec<String>,
    /// Resolver labels the chain does not back.
    pub false_labels: Vec<FalseLabel>,
    /// Chain names the resolver leaves out.
    pub hidden: Vec<String>,
    /// `Some(true)` when a resolver was compared and matched the chain,
    /// `Some(false)` when it did not, `None` when none was compared.
    pub resolver_honest: Option<bool>,
}

/// Names bound to `address` on chain, compared with `snapshot` if given.
pub fn whois(
    local: &LocalRegistry,
    address: &str,
    snapshot: Option<&RemoteSnapshot>,
) -> Result<WhoisReport, LocalError> {
    let chain = local.by_address(address)?;
    let Some(snap) = snapshot else {
        return Ok(WhoisReport {
            address: address.to_string(),
            verified_names: chain,
            resolver: None,
            resolver_labels: Vec::new(),
            false_labels: Vec::new(),
            hidden: Vec::new(),
            resolver_honest: None,
        });
    };
    let served: Vec<&Record> = snap
        .records
        .iter()
        .filter(|r| r.address == address)
        .collect();
    let mut false_labels = Vec::new();
    for s in &served {
        if !chain.iter().any(|c| c.name == s.name) {
            false_labels.push(FalseLabel {
                name: s.name.clone(),
                chain_address: local.get(&s.name)?.map(|r| r.address),
            });
        }
    }
    let hidden: Vec<String> = chain
        .iter()
        .filter(|c| !served.iter().any(|s| s.name == c.name))
        .map(|c| c.name.clone())
        .collect();
    let honest = false_labels.is_empty() && hidden.is_empty();
    Ok(WhoisReport {
        address: address.to_string(),
        verified_names: chain,
        resolver: Some(snap.url.clone()),
        resolver_labels: served.iter().map(|s| s.name.clone()).collect(),
        false_labels,
        hidden,
        resolver_honest: Some(honest),
    })
}
