//! `zns-verifier` command line.
//!
//! ```text
//! zns-verifier [--network testnet|mainnet] [--db PATH] sync
//! zns-verifier [--network ...] verify  [--resolver URL] [--json] [--no-sync]
//! zns-verifier [--network ...] resolve NAME [--resolver URL] [--no-sync]
//! zns-verifier [--network ...] whois ADDRESS [--no-sync]
//! ```
//! Exit codes: 0 ok, 1 refusal/alarm, 2 usage or infrastructure error.

use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};
use zns_verifier::audit::{audit, EntryStatus};
use zns_verifier::networks::{by_name, ZnsNetwork};
use zns_verifier::{resolve, LocalRegistry, RemoteResolver, ResolveError};

#[derive(Parser)]
#[command(name = "zns-verifier", version, about = "Verify Zcash Names against the chain, not a server")]
struct Cli {
    /// testnet or mainnet (mainnet is read-only by nature: this tool never spends).
    #[arg(long, default_value = "testnet", global = true)]
    network: String,
    /// Registry database path (default: zns-<network>.sqlite in the current directory).
    #[arg(long, global = true)]
    db: Option<String>,
    /// Do not sync to the chain tip first; use the stored verified height.
    #[arg(long, global = true)]
    no_sync: bool,
    /// Fast mode: start from this registry snapshot instead of the mint
    /// birthday. It is trusted up to its own height; everything after is
    /// verified from the chain. Requires --snapshot-sha256.
    #[arg(long, global = true, requires = "snapshot_sha256")]
    snapshot: Option<String>,
    /// Expected sha256 of the --snapshot file.
    #[arg(long, global = true)]
    snapshot_sha256: Option<String>,
    /// Offline: no network at all. Answers come from the local cache, with
    /// its block height and age, and are refused if it is older than
    /// --max-age-mins.
    #[arg(long, global = true)]
    offline: bool,
    /// Oldest cache an offline answer may use, in minutes.
    #[arg(long, default_value_t = 24 * 60, global = true)]
    max_age_mins: u64,
    /// Upper bound for a sync, in seconds.
    #[arg(long, default_value_t = 900, global = true)]
    sync_timeout: u64,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Sync the local registry from the mint birthday (or last position) to the tip.
    Sync,
    /// Compare a resolver's full list with the chain-derived registry.
    Verify {
        /// Resolver URL (default: the deployment's first public resolver).
        #[arg(long)]
        resolver: Option<String>,
        /// Print the report as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Resolve a name from the chain-derived registry; refuse on any doubt.
    Resolve {
        /// Name, with or without .zec / .zcash.
        name: String,
        /// Cross-check against this resolver (its full list is fetched; the name is never sent).
        #[arg(long)]
        resolver: Option<String>,
        /// Print the result as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Names currently bound to an address, from the chain-derived registry.
    Whois {
        /// Unified address.
        address: String,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn".into()),
        )
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    match run(cli).await {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

async fn run(cli: Cli) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let net: ZnsNetwork = by_name(&cli.network).ok_or("network must be testnet or mainnet")?;
    let db = cli.db.clone().unwrap_or_else(|| format!("zns-{}.sqlite", net.name));
    let local = match (&cli.snapshot, &cli.snapshot_sha256) {
        (Some(snapshot), Some(sha)) => {
            let (local, floor) = LocalRegistry::open_from_snapshot(net, snapshot, sha, &db)?;
            eprintln!(
                "FAST MODE: trusting snapshot {snapshot} (sha256 {}…) up to block {floor}.\n\
                 Blocks after {floor} are verified from the chain; block {} must link to the snapshot's block {floor}.\n\
                 Run without --snapshot (make demo) to rebuild everything from the mint birthday {}.",
                &sha[..16.min(sha.len())],
                floor + 1,
                net.mint_birthday
            );
            local
        }
        _ => LocalRegistry::open(net, &db)?,
    };

    if cli.offline {
        if matches!(cli.cmd, Cmd::Verify { .. } | Cmd::Sync) {
            return Err("--offline answers resolve and whois only".into());
        }
        let (height, age) = local.fresh_enough(Duration::from_secs(cli.max_age_mins * 60))?;
        eprintln!(
            "OFFLINE: answering from the local cache, verified to block {height}, synced {} min ago. Newer registrations or changes are not seen.",
            age / 60
        );
    } else if !cli.no_sync || matches!(cli.cmd, Cmd::Sync) {
        let before = local.synced_height()?;
        eprintln!(
            "syncing {} registry from {} via lightwalletd …",
            net.name,
            before.map_or(format!("mint birthday {}", net.mint_birthday), |h| format!("block {h}"))
        );
        let out = local.sync_to_tip(Duration::from_secs(cli.sync_timeout)).await?;
        eprintln!("registry verified to block {} (tip {})", out.to, out.tip);
    }

    let timeout = Duration::from_secs(20);
    match cli.cmd {
        Cmd::Sync => Ok(ExitCode::SUCCESS),
        Cmd::Verify { resolver, json } => {
            let url = resolver.unwrap_or_else(|| net.default_resolvers[0].to_string());
            let snapshot = RemoteResolver::new(url, timeout).snapshot().await?;
            let report = audit(&local, &snapshot)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("resolver   {}", report.resolver);
                println!(
                    "registry key matches pinned: {}",
                    if report.viewing_key_matches_pinned { "yes" } else { "NO — ALARM" }
                );
                println!(
                    "heights    local {}  resolver {}",
                    report.local_height,
                    report.resolver_height.map_or("?".into(), |h| h.to_string())
                );
                println!(
                    "two checks  {} name transactions judged by the zns-resolver engine and by zns-verify::authorized_transition; {} disagreements",
                    report.transitions_checked,
                    report.disputed.len()
                );
                for d in &report.disputed {
                    println!(
                        "  DISPUTED {} {} at {} (tx {}): engine {} / zns-verify {}",
                        d.name, d.action, d.height, d.txid, d.engine, d.zns_verify
                    );
                }
                for e in &report.entries {
                    let line = match &e.status {
                        EntryStatus::Verified => "verified".to_string(),
                        EntryStatus::Mismatch { fields, chain, resolver } => format!(
                            "MISMATCH {fields:?}: chain {} vs resolver {}",
                            short(&chain.address),
                            short(&resolver.address)
                        ),
                        EntryStatus::NotOnChain { .. } => "NOT ON CHAIN (resolver invented it)".into(),
                        EntryStatus::HiddenByResolver { .. } => "HIDDEN by resolver".into(),
                        EntryStatus::AheadOfLocalSync { resolver } => {
                            format!("pending (resolver at {}, newer than local sync)", resolver.height)
                        }
                    };
                    println!("  {:<24} {line}", e.name);
                }
                let (v, a, p) = report.counts();
                println!("summary    {v} verified, {a} alarms, {p} pending");
            }
            Ok(if report.is_clean() { ExitCode::SUCCESS } else { ExitCode::from(1) })
        }
        Cmd::Resolve { name, resolver, json } => {
            let resolver = resolver.filter(|_| !cli.offline);
            let snapshot = match resolver {
                None => None,
                Some(url) => match RemoteResolver::new(url, timeout).snapshot().await {
                    Ok(snap) => Some(snap),
                    Err(e) => {
                        eprintln!("note: resolver not consulted ({e}); answering from the chain alone");
                        None
                    }
                },
            };
            match resolve(&local, &name, snapshot.as_ref()) {
                Ok(r) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&r)?);
                    } else {
                        println!("{}", r.record.address);
                        eprintln!(
                            "verified on chain: {} {} at block {} (tx {}); registry verified to {}{}",
                            r.record.name,
                            r.record.last_action,
                            r.record.height,
                            r.record.txid,
                            r.verified_at_height,
                            match r.resolver_agrees {
                                Some(true) => "; resolver agrees",
                                Some(false) => "; resolver DISAGREES",
                                None => "",
                            }
                        );
                    }
                    for l in &r.lookalikes {
                        let older = r.shadowed_by_older().iter().any(|o| o.name == l.name);
                        eprintln!(
                            "WARNING: {} looks like {} ({:?}), a different registered name bound to {}, claimed at block {}{}. Check which one you mean.",
                            r.record.name,
                            l.name,
                            l.reason,
                            short(&l.address),
                            l.claimed_at.map_or("?".into(), |h| h.to_string()),
                            if older { ", BEFORE this one" } else { "" }
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
                Err(e @ (ResolveError::NotSynced
                | ResolveError::NotRegistered { .. }
                | ResolveError::ResolverKeyMismatch { .. }
                | ResolveError::ResolverDisagrees { .. }
                | ResolveError::InvalidName(_)
                | ResolveError::Disputed { .. })) => {
                    eprintln!("REFUSED: {e}");
                    if let ResolveError::ResolverDisagrees { chain, resolver, .. } = &e {
                        eprintln!(
                            "  chain says    {}",
                            chain.as_ref().map_or("(no registration)".into(), |c| c.address.clone())
                        );
                        eprintln!(
                            "  resolver says {}",
                            resolver.as_ref().map_or("(no registration)".into(), |c| c.address.clone())
                        );
                    }
                    Ok(ExitCode::from(1))
                }
                Err(e) => Err(e.into()),
            }
        }
        Cmd::Whois { address } => {
            let names = local.by_address(&address)?;
            if names.is_empty() {
                println!("(no names bound to this address)");
            }
            for r in names {
                println!("{} (block {}, {})", r.name, r.height, r.last_action);
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn short(a: &str) -> String {
    if a.len() > 24 {
        format!("{}…{}", &a[..14], &a[a.len() - 6..])
    } else {
        a.to_string()
    }
}
