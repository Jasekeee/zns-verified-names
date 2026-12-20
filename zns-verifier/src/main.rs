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
#[command(
    name = "zns-verifier",
    version,
    about = "Verify Zcash Names against the chain, not a server"
)]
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
        /// Compare with the names this resolver attaches to the address
        /// (its full list is fetched; the address is never sent).
        #[arg(long)]
        resolver: Option<String>,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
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
    let db = cli
        .db
        .clone()
        .unwrap_or_else(|| format!("zns-{}.sqlite", net.name));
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
            before.map_or(format!("mint birthday {}", net.mint_birthday), |h| format!(
                "block {h}"
            ))
        );
        let out = local
            .sync_to_tip(Duration::from_secs(cli.sync_timeout))
            .await?;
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
                    if report.viewing_key_matches_pinned {
                        "yes"
                    } else {
                        "NO — ALARM"
                    }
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
                        EntryStatus::Mismatch {
                            fields,
                            chain,
                            resolver,
                        } => format!(
                            "MISMATCH {fields:?}: chain {} vs resolver {}",
                            short(&chain.address),
                            short(&resolver.address)
                        ),
                        EntryStatus::NotOnChain { .. } => {
                            "NOT ON CHAIN (resolver invented it)".into()
                        }
                        EntryStatus::HiddenByResolver { .. } => "HIDDEN by resolver".into(),
                        EntryStatus::AheadOfLocalSync { resolver } => {
                            format!(
                                "pending (resolver at {}, newer than local sync)",
                                resolver.height
                            )
                        }
                    };
                    println!("  {:<24} {line}", e.name);
                }
                let (v, a, p) = report.counts();
                println!("summary    {v} verified, {a} alarms, {p} pending");
            }
            Ok(if report.is_clean() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Cmd::Resolve {
            name,
            resolver,
            json,
        } => {
            let resolver = resolver.filter(|_| !cli.offline);
            let snapshot = match resolver {
                None => None,
                Some(url) => {
                    match RemoteResolver::new(url, timeout).snapshot().await {
                        Ok(snap) => Some(snap),
                        Err(e) => {
                            eprintln!("note: resolver not consulted ({e}); answering from the chain alone");
                            None
                        }
                    }
                }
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
                Err(
                    e @ (ResolveError::NotSynced
                    | ResolveError::NotRegistered { .. }
                    | ResolveError::ResolverKeyMismatch { .. }
                    | ResolveError::ResolverDisagrees { .. }
                    | ResolveError::InvalidName(_)
                    | ResolveError::Disputed { .. }),
                ) => {
                    if let ResolveError::ResolverDisagrees {
                        name,
                        chain,
                        resolver,
                        fields,
                    } = &e
                    {
                        let url = snapshot.as_ref().map_or("?", |s| s.url.as_str());
                        show::lie_about_name(
                            name,
                            url,
                            resolver.as_deref(),
                            chain.as_deref(),
                            fields,
                        );
                    } else {
                        eprintln!("REFUSED: {e}");
                    }
                    Ok(ExitCode::from(1))
                }
                Err(e) => Err(e.into()),
            }
        }
        Cmd::Whois { address, resolver } => {
            let chain = local.by_address(&address)?;
            let Some(url) = resolver.filter(|_| !cli.offline) else {
                if chain.is_empty() {
                    println!("(no names bound to this address)");
                }
                for r in chain {
                    println!("{} (block {}, {})", r.name, r.height, r.last_action);
                }
                return Ok(ExitCode::SUCCESS);
            };
            let snapshot = RemoteResolver::new(url, timeout).snapshot().await?;
            let served: Vec<_> = snapshot
                .records
                .iter()
                .filter(|r| r.address == address)
                .cloned()
                .collect();
            let real = served
                .iter()
                .map(|s| local.get(&s.name))
                .collect::<Result<Vec<_>, _>>()?;
            let honest = show::whois(&address, &snapshot.url, &served, &chain, &real);
            Ok(if honest {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
    }
}

/// Side-by-side panels for the moment a resolver lies (the demo's key frame).
mod show {
    use std::io::IsTerminal;
    use zns_verifier::Record;

    struct Paint(bool);
    impl Paint {
        fn new() -> Self {
            let forced = std::env::var_os("FORCE_COLOR").is_some();
            let off = std::env::var_os("NO_COLOR").is_some();
            Paint(!off && (forced || std::io::stdout().is_terminal()))
        }
        fn wrap(&self, code: &str, s: &str) -> String {
            if self.0 {
                format!("\x1b[{code}m{s}\x1b[0m")
            } else {
                s.to_string()
            }
        }
        fn red(&self, s: &str) -> String {
            self.wrap("1;31", s)
        }
        fn green(&self, s: &str) -> String {
            self.wrap("1;32", s)
        }
        fn yellow(&self, s: &str) -> String {
            self.wrap("1;33", s)
        }
        fn dim(&self, s: &str) -> String {
            self.wrap("2", s)
        }
        fn bold(&self, s: &str) -> String {
            self.wrap("1", s)
        }
    }

    fn rule(p: &Paint, title: &str) {
        println!(
            "{}",
            p.dim(&format!(
                "── {title} {}",
                "─".repeat(70usize.saturating_sub(title.len()))
            ))
        );
    }

    /// Long enough to tell two addresses apart at a glance, short enough for a frame.
    fn addr(a: &str) -> String {
        if a.len() > 30 {
            format!("{}…{}", &a[..18], &a[a.len() - 10..])
        } else {
            a.to_string()
        }
    }

    fn origin(r: &Record) -> String {
        format!(
            "{} at block {}, tx {}…",
            r.last_action,
            r.height,
            &r.txid[..16.min(r.txid.len())]
        )
    }

    /// A resolver served a wrong record for `name`.
    pub fn lie_about_name(
        name: &str,
        url: &str,
        served: Option<&Record>,
        chain: Option<&Record>,
        fields: &[&'static str],
    ) {
        let p = Paint::new();
        println!();
        rule(&p, &format!("A wallet that trusts the name server ({url})"));
        match served {
            Some(s) => {
                println!(
                    "  {} {}  →  {}",
                    p.bold("pay"),
                    p.bold(&format!("{name}.zec")),
                    p.red(&addr(&s.address))
                );
                println!("  {}", p.dim("(the server's word; nothing checks it)"));
            }
            None => println!("  {name}.zec  →  {}", p.red("\"not registered\"")),
        }
        rule(
            &p,
            "zns-verifier: the Zcash chain, checked with the registry's viewing key",
        );
        match chain {
            Some(c) => {
                println!(
                    "  {} {}  →  {}",
                    p.bold("pay"),
                    p.bold(&format!("{name}.zec")),
                    p.green(&addr(&c.address))
                );
                println!("  {}", p.dim(&format!("Name Note {}", origin(c))));
            }
            None => println!("  {name}.zec  →  {}", p.green("no registration on chain")),
        }
        rule(&p, "verdict");
        println!(
            "  {}  the server lied about {name}.zec ({}). Nothing is sent.",
            p.red("REFUSED"),
            fields.join(", ")
        );
        println!();
    }

    /// Names a resolver attaches to `address`, against the chain. Returns
    /// whether they agree.
    pub fn whois(
        address: &str,
        url: &str,
        served: &[Record],
        chain: &[Record],
        real: &[Option<Record>],
    ) -> bool {
        let p = Paint::new();
        let names = |rs: &[Record]| -> Vec<String> {
            rs.iter().map(|r| format!("{}.zec", r.name)).collect()
        };
        let false_labels: Vec<&Record> = served
            .iter()
            .filter(|s| !chain.iter().any(|c| c.name == s.name))
            .collect();
        let hidden: Vec<&Record> = chain
            .iter()
            .filter(|c| !served.iter().any(|s| s.name == c.name))
            .collect();
        println!();
        println!("  address  {}", p.bold(&addr(address)));
        rule(
            &p,
            &format!("A wallet that trusts the name server ({url}) labels it"),
        );
        if served.is_empty() {
            println!("  (no name)");
        }
        for n in names(served) {
            let bad = false_labels.iter().any(|f| format!("{}.zec", f.name) == n);
            println!("  {}", if bad { p.red(&n) } else { n });
        }
        rule(&p, "zns-verifier: names the chain binds to this address");
        if chain.is_empty() {
            println!("  {}", p.green("no name is bound to this address"));
        }
        for c in chain {
            println!(
                "  {}  {}",
                p.green(&format!("{}.zec", c.name)),
                p.dim(&format!("Name Note {}", origin(c)))
            );
        }
        rule(&p, "verdict");
        let honest = false_labels.is_empty() && hidden.is_empty();
        if honest {
            println!("  {}  the server's labels match the chain", p.green("OK"));
        }
        for f in &false_labels {
            let owner = served
                .iter()
                .zip(real)
                .find(|(s, _)| s.name == f.name)
                .and_then(|(_, r)| r.as_ref())
                .map_or("is not registered at all".to_string(), |r| {
                    format!("belongs to {}", addr(&r.address))
                });
            println!(
                "  {}  {}.zec is NOT this address. On chain it {owner}.",
                p.red("FALSE LABEL"),
                f.name,
            );
            println!(
                "  {}",
                p.dim(
                    "A payment history labelled from the server's list would show this name here."
                )
            );
        }
        for h in &hidden {
            println!(
                "  {}  the server hides {}.zec, which the chain binds here",
                p.yellow("HIDDEN"),
                h.name
            );
        }
        println!();
        honest
    }
}

fn short(a: &str) -> String {
    if a.len() > 24 {
        format!("{}…{}", &a[..14], &a[a.len() - 6..])
    } else {
        a.to_string()
    }
}
