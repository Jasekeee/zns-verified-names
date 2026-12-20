# ZNS Sentinel

**Nym protects who you're looking up. We verify who you're paying.**

A static site (no backend, no third-party requests) that shows what
`zns-verifier` found, so anyone can see the idea without building Rust:

- **Check a name.** Type a name (or press ⌘K) and get a certificate of verification:
  address, Name Note transaction, block, both admission checks, the name
  server's answer and the lightwalletd cross-check. Copy the address,
  download the proof as JSON, or share a permanent link (`#/name/<name>`).
- **Attack lab.** Pick a mainnet name and a lie: address substitution, a
  replayed old address, or an invented lookalike name. An animated diagram
  replays what zns-verifier did: the lie reaches the wallet, the chain
  disagrees, the payment is blocked.
- **Registry.** Every mainnet name, sortable and filterable, with a proof
  panel per name (`#/registry/<name>`).
- **Developers.** The README's Rust, TypeScript and CLI examples.
- **API.** Static JSON, one file per name plus an index: `api/v1/index.json`
  and `api/v1/names/<name>.json`. A snapshot at one block, not a live lookup.
- **Findings.** F1 from the main README.

Ivory and midnight themes, guilloche patterns and a wax seal drawn in code
(no images), keyboard navigation, reduced-motion support. Lighthouse
on the local build (Dec 20, no compression): desktop 100 / 100 / 100 / 100,
mobile 91-93 / 100 / 100 / 100 (performance / accessibility / best practices / SEO).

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
python3 sentinel/tools/precompute.py     # runs zns-verifier; about 2 minutes after the first sync
python3 sentinel/tools/build_api.py      # api/v1 from data/*.json (no new verification)
python3 -m http.server -d sentinel 8765  # preview at http://127.0.0.1:8765
```

`og.png` (the link preview, 1200x630) is a screenshot of the site's first
screen. Fonts: Latin-only subsets of EB Garamond and JetBrains Mono (`fonts/`, SIL
Open Font License); italics use the system's old-style italic.
