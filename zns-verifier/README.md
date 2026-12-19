# zns-verifier

Zcash Names checked against the chain: a Rust library and CLI. It rebuilds
the ZNS registry from the blockchain with the registry's pinned viewing key,
answers `resolve` and `whois` from that, and treats a ZNS name server only
as a second opinion. Any disagreement is a refusal.

The project overview, results, threat model and findings are in the
[repository README](../README.md).

## CLI

```sh
cargo build --release
B=target/release

$B/zns-verifier sync                                   # testnet registry from the mint birthday to the tip
$B/zns-verifier verify [--resolver URL] [--json]       # audit a name server against the chain
$B/zns-verifier resolve NAME [--resolver URL] [--json] # chain answer; refuses if the server disagrees
$B/zns-verifier whois UNIFIED_ADDRESS [--resolver URL] # names the chain binds to an address
$B/zns-verifier --offline resolve NAME                 # from the cache, with its height and age
$B/mock-resolver --mode honest|evil|wrongkey|down [--target NAME] [--port 8090]
```

Global flags: `--network testnet|mainnet` (read-only on both), `--db PATH`,
`--no-sync`, `--snapshot FILE --snapshot-sha256 HEX` (fast mode: trusts the
file up to its block), `--offline [--max-age-mins 1440]`,
`--sync-timeout SECS`.

Exit codes: `0` ok, `1` refusal or alarm, `2` usage or infrastructure error.

## Library

```rust
use std::time::Duration;
use zns_verifier::{resolve, LocalRegistry, RemoteResolver, TESTNET};

let local = LocalRegistry::open(TESTNET, "zns-testnet.sqlite")?;
local.sync_to_tip(Duration::from_secs(900)).await?;
let server = RemoteResolver::new(TESTNET.default_resolvers[0], Duration::from_secs(20))
    .snapshot()
    .await
    .ok(); // an unreachable server is fine: the answer comes from the chain
let answer = resolve(&local, "almatymeetup.zec", server.as_ref())?; // Err = do not pay
```

`snapshot_with(url, post)` takes the server's list over any transport; the
Zingo wallet passes zingolib's `NetworkAccess::post`, which goes through
Nym. Features: `cli` (default; the binaries), `http-client`
(`RemoteResolver`, mock server), `test-fixtures` (helpers for downstream
tests).

## Files

- `src/registry/`: the admission engine vendored from zns-resolver;
  [VENDORED.md](VENDORED.md) lists what was copied and changed.
- `snapshots/`: the fast-mode registry snapshot and its manifest.
- `src/scenario_tests.rs`: end-to-end scenarios on real testnet records.

License: MIT OR Apache-2.0.
