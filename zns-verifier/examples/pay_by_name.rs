//! Check a name against the chain before paying it.
//!
//! cargo run --example pay_by_name -- amsterdam.zec [registry.sqlite]
use std::time::Duration;
use zns_verifier::{resolve, LocalRegistry, RemoteResolver, TESTNET};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_else(|| "amsterdam.zec".into());
    let db = args.next().unwrap_or_else(|| "zns-testnet.sqlite".into());

    let local = LocalRegistry::open(TESTNET, db)?; // keyed to the pinned registry UFVK
    local.sync_to_tip(Duration::from_secs(900)).await?; // Name Notes from the chain
    let server = RemoteResolver::new(TESTNET.default_resolvers[0], Duration::from_secs(20))
        .snapshot()
        .await
        .ok(); // whole list, second opinion only; unreachable is fine
    match resolve(&local, &name, server.as_ref()) {
        Ok(a) if a.safe_to_pay() => println!("pay {}", a.record.address),
        Ok(a) => println!(
            "ask the user first: {} imitates an older name",
            a.record.name
        ),
        Err(refusal) => println!("do not pay: {refusal}"),
    }
    Ok(())
}
