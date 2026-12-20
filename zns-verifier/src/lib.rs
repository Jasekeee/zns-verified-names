//! # zns-verifier
//!
//! A wallet-side verifier for Zcash Names (ZNS).
//!
//! A wallet that pays `alice.zec` today trusts whatever a resolver server says
//! `alice` maps to. This crate removes that server from the chain of trust:
//!
//! 1. [`local::LocalRegistry`] rebuilds the name registry from the chain itself,
//!    by trial-decrypting the registry's Name Notes with the registry viewing key
//!    that is **pinned in source** ([`networks`]), from the mint's birthday to the
//!    chain tip. Admission (memo grammar, rseed binding, spend lineage) is the
//!    zns-resolver engine, vendored in `registry/`.
//! 2. [`audit`] compares any resolver's answers with that local registry.
//! 3. [`resolve`] answers a name **only** from the verified local registry and
//!    refuses (fails closed) when a resolver disagrees with the chain.

pub mod audit;
pub mod crosscheck;
pub mod local;
#[cfg(feature = "http-client")]
pub mod mock;
pub mod name;
pub mod networks;
pub mod remote;
pub mod resolve;
pub mod similar;
pub mod whois;

// Vendored engine: some read APIs (event log, paging) are kept for the
// upcoming history and ownership-change features.
#[allow(dead_code)]
mod registry;

#[cfg(all(test, feature = "http-client"))]
mod scenario_tests;

pub use audit::{audit, AuditReport, EntryStatus};
pub use local::{LocalRegistry, Record, SyncOutcome};
pub use networks::{ZnsNetwork, MAINNET, TESTNET};
#[cfg(feature = "http-client")]
pub use remote::RemoteResolver;
pub use remote::{snapshot_with, RemoteSnapshot};
pub use resolve::{resolve, Resolution, ResolveError};
pub use whois::{whois, FalseLabel, WhoisReport};

/// Network used by the vendored registry's own unit tests.
#[cfg(test)]
pub(crate) const NETWORK: zcash_protocol::consensus::Network =
    zcash_protocol::consensus::Network::TestNetwork;
