//! Demo/test stand-in for a ZNS resolver.
//!
//! Snapshots a real resolver's list once (or starts empty), then serves it in
//! one of four modes on a local port:
//!
//! ```text
//! mock-resolver --upstream https://light.zcash.me/zns-testnet --mode evil \
//!     --target amsterdam --port 8090
//! ```

use std::net::SocketAddr;
use std::time::Duration;

use clap::{Parser, ValueEnum};
use zns_verifier::mock::{serve, MockState, Mode};
use zns_verifier::RemoteResolver;

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Honest,
    Evil,
    Wrongkey,
    Down,
}

#[derive(Parser)]
#[command(
    name = "mock-resolver",
    about = "Local ZNS resolver stand-in: honest, evil, wrongkey or down"
)]
struct Args {
    /// Real resolver to snapshot at startup.
    #[arg(long, default_value = "https://light.zcash.me/zns-testnet")]
    upstream: String,
    /// Behaviour.
    #[arg(long, value_enum, default_value = "honest")]
    mode: ModeArg,
    /// Name to hijack in evil mode.
    #[arg(long, default_value = "amsterdam")]
    target: String,
    /// Address served for the target in evil mode (default: the address of
    /// `--evil-from`, else another registered name's address).
    #[arg(long)]
    evil_address: Option<String>,
    /// Registered name whose address the evil server serves for the target.
    /// A fixed test name keeps the demo's output the same as new names appear.
    #[arg(long, default_value = "wizardtest")]
    evil_from: String,
    /// Local port.
    #[arg(long, default_value_t = 8090)]
    port: u16,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let upstream = RemoteResolver::new(&args.upstream, Duration::from_secs(20));
    let status = upstream.status().await?;
    let records = upstream.all_names().await?;
    // Default: a real, valid address registered to some *other* address than
    // the target's (several names can share one address, so compare addresses).
    let real = records
        .iter()
        .find(|r| r.name == args.target)
        .map(|r| r.address.clone());
    let evil_address = args.evil_address.clone().unwrap_or_else(|| {
        let preferred = records.iter().filter(|r| r.name == args.evil_from);
        preferred
            .chain(records.iter())
            .map(|r| r.address.clone())
            .find(|a| Some(a) != real.as_ref())
            .unwrap_or_else(|| "utest1attackercontrolledaddress".into())
    });
    if real.as_ref() == Some(&evil_address) {
        return Err("evil address equals the real one; pass --evil-address".into());
    }
    let mode = match args.mode {
        ModeArg::Honest => Mode::Honest,
        ModeArg::Evil => Mode::Evil {
            target: args.target.clone(),
            evil_address,
        },
        ModeArg::Wrongkey => Mode::WrongKey,
        ModeArg::Down => Mode::Down,
    };
    let state = MockState {
        records,
        viewing_key: status.viewing_key.unwrap_or_default(),
        synced_height: status.synced_height.unwrap_or(0),
        mode: mode.clone(),
    };
    let (addr, handle) = serve(state, SocketAddr::from(([127, 0, 0, 1], args.port))).await?;
    eprintln!(
        "mock resolver ({mode:?}) on http://{addr}  (snapshot of {})",
        args.upstream
    );
    handle.await?;
    Ok(())
}
