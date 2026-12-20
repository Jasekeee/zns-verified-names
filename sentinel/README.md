# ZNS Sentinel

**Nym protects who you're looking up. We verify who you're paying.**

A static site (no backend, no third-party requests) that shows what
`zns-verifier` found, so anyone can see the idea without building Rust:

- **Attack Lab.** Pick a mainnet name and a lie: address substitution, a
  replayed old address, or an invented lookalike name. The left panel is what a
  lying name server says, the right panel is what the chain says and the
  verifier's verdict.
- **Registry.** Every mainnet name as rebuilt from the chain with the
  registry's pinned viewing key: address, block, Name Note txid, and whether
  both admission checks (the zns-resolver engine and
  `zns_verify::authorized_transition`) admit its transaction.
- **Findings.** F1 from the main README.

## Where the numbers come from

`tools/precompute.py` runs the real `zns-verifier` (read-only) and writes
`data/*.json`; the page only displays those files.

1. `zns-verifier --network mainnet verify --json` syncs the registry from
   the chain and audits the public name server (`main.zcashnames.com`).
2. `zns-verifier resolve <name> --json` for every name gives its chain record.
3. A local lying name server (in `precompute.py`) copies the public list and
   lies one way at a time; `zns-verifier resolve ... --resolver <it> --json`
   is run for every name and every lie. All 880 runs were refused (exit 1).
4. The step-1 run uses `--cross-check` against two more lightwalletd servers
   (zec.rocks and us.zec.stardust.rest): every Name Note transaction and the
   verified block's hash must match on both, or the build stops.

The attacker address is synthetic (`u1simulatedattacker...`), not a real
wallet. A replayed old address needs a name whose address really changed on
chain: on mainnet only `craftsoldier` and `zecsy` qualify.

What the page does **not** do: it does not check the chain in your browser
and does not use Nym. It shows a saved report, with its block height and
time. To check for yourself, run the verifier (main README, `make demo-fast`
or `make audit-mainnet`).

## Rebuild the data

```sh
cd zns-verifier && cargo build --release && cd ..
python3 sentinel/tools/precompute.py     # about 1 minute after the first sync
python3 -m http.server -d sentinel 8765  # preview at http://127.0.0.1:8765
```
