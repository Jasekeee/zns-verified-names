# Verified Zcash Names for Zingo: Nym protects who you're looking up. We verify who you're paying.

**What:** a verification layer for Zcash Names (`alice.zec` → a Zcash address), built to plug into any wallet and working in zingo-cli today: names are checked against the chain, not trusted from a name server.
**For:** wallet developers (a Rust crate and a CLI with JSON output) and Zingo users (send by name, names in payment history).
**Try it:** the [ZNS Sentinel](https://jasekeee.github.io/zns-verified-names/sentinel/) site in a browser, or `git clone --recursive https://github.com/Jasekeee/zns-verified-names && cd zns-verified-names && make demo-fast`.

When you send to `alice.zec`, a wallet asks a ZNS name server which address
that is, and pays whatever comes back. If the server is wrong, hacked or
coerced, the money goes to someone else and nothing in the wallet notices.

This project removes the name server from the chain of trust. The wallet
rebuilds the Zcash Names registry from the blockchain with the registry's
public viewing key, answers from that, and compares the server's list only
as a second opinion. Any disagreement is a refusal, with the reason on
screen.

![A lying name server, the chain's answer, and the refusal](docs/refusal.gif)

**Three approaches to paying a name**

| | 1. Trust the server's list | 2. Private lookup over Nym | **3. This project** |
|---|---|---|---|
| Name server sees your IP | yes, over a direct connection | no (Nym) | **no** in the wallet (Nym); yes from the CLI (`--resolver` is plain HTTPS) |
| Name server sees which name you look up | no (whole list) | **yes** (one name per query) | **no** (whole list) |
| A lying or hacked server can redirect your payment | **yes** | **yes** | **no**: the answer is checked against the chain; any disagreement is a refusal |
| Works when the name server is down | no | no | **yes**, from the local registry |

Footnote: the registry itself is synced from a lightwalletd server directly,
not over Nym. That server sees your IP and that you download blocks, but not
which name you look up ([Limitations](#7-limitations)).

| | |
|---|---|
| **Zingo challenge** | Zcash Names in zingolib and zingo-cli: private lookups over Nym (`NetworkAccess::post`), send by name, names in payment history (reverse lookup), all checked against the chain. |
| **Developer tool** | `zns-verifier`: a Rust crate and CLI that any wallet or interface (Zingo PC, Zingo mobile, an explorer) can put under its name lookups as a verification layer. |
| **Proof** | Two real testnet payments by name (below). On Dec 20, 2026 every name was verified against the chain: testnet 27/27 (block 4,764,934, 06:12 UTC) and mainnet 439/439 (block 3,695,828, 06:30 UTC, and confirmed by two lightwalletd servers with `--cross-check`), with 0 disagreements between the two implementations of the admission rules. |

Video: [pitch video, 2:40](https://t.me/zcashkz/595/1717) (Telegram) · Testnet payments by name:
[`0c6cc102…a724`](#6-testing) (amsterdam.zec), [`fe5e909d…5467`](#6-testing)
(almatymeetup.zec) · Findings: [F1](#8-findings)

## Use it in your wallet

**Rust** (`examples/pay_by_name.rs`, `cargo run --example pay_by_name -- amsterdam.zec`):

```rust
let local = LocalRegistry::open(TESTNET, "zns-testnet.sqlite")?; // pinned registry UFVK
local.sync_to_tip(Duration::from_secs(900)).await?;              // Name Notes from the chain
let server = RemoteResolver::new(TESTNET.default_resolvers[0], Duration::from_secs(20))
    .snapshot().await.ok();                 // whole list, second opinion; unreachable is fine
match resolve(&local, &name, server.as_ref()) {
    Ok(a) if a.safe_to_pay() => println!("pay {}", a.record.address),
    Ok(a) => println!("ask the user first: {} imitates an older name", a.record.name),
    Err(refusal) => println!("do not pay: {refusal}"),
}
```

**TypeScript / Electron** (any language that can run a process): call the CLI
with `--json`. Exit code `0` is an answer, `1` a refusal (both print JSON),
`2` means nothing could be checked.

```ts
import { execFile } from "node:child_process";
import { promisify } from "node:util";
const run = promisify(execFile);

export async function checkName(name: string) {
  try {
    const { stdout } = await run("zns-verifier", ["--network", "mainnet", "resolve", name, "--json"]);
    return JSON.parse(stdout);                       // { ok: true, safe_to_pay, address, txid, height, ... }
  } catch (e: any) {
    if (e.code === 1) return JSON.parse(e.stdout);   // { ok: false, code: "resolver_disagrees" | "not_registered" | ..., message }
    throw e;                                         // could not check: do not pay
  }
}
// Pay only when ok && safe_to_pay. For history labels: zns-verifier whois <address> --resolver <url> --json
```

Both snippets were run against testnet: `amsterdam.zec` returns its address,
`amsterdarn` returns `{"ok": false, "code": "not_registered", "did_you_mean": [amsterdam ...]}`,
`wizsimtest9b` is `safe_to_pay: false` (it imitates an older name).

## 1. Team

Solo entry by **Jake Medetkhan** (GitHub: [Jasekeee](https://github.com/Jasekeee)), a
non-developer: problem choice, design decisions, testing on testnet, the
demo and the video script. The code was written with AI assistants (see
section 11).

## 2. Description

**Problem.** Zcash Names (ZNS) let you pay `alice.zec` instead of a long
unified address. Today a wallet learns the address from a name server, and
the server is trusted completely.

**Solution.** Treat the server as a witness, not a judge. The wallet keeps
its own copy of the registry, rebuilt from Name Notes on the chain, and
refuses whenever the server's story differs.

Downloading a name server's whole list is a good privacy step: the server
cannot see which name you look up. It does not make the answers true. A
wallet that labels payment history or resolves `send alice.zec` from that
list shows whatever the server put in it. A server can be wrong in several
ways: compromised, coerced, stale, or indexing another registry.

The server rebinds one name (`make demo-video`, real testnet data):

```text
── A wallet that trusts the name server ─────────────────────────────
  pay amsterdam.zec  →  utest1rxratlyd0qu2…vxgvl8s35c
── zns-verifier: the Zcash chain, checked with the registry's viewing key
  pay amsterdam.zec  →  utest15wkva8zqqqhw…qtpuv3vty7
  Name Note claim at block 4619166, tx aedb4598cdf5323a…
── verdict ──────────────────────────────────────────────────────────
  REFUSED  the server lied about amsterdam.zec (address). Nothing is sent.
```

The same lie in payment history (`whois`):

```text
── A wallet that trusts the name server labels it
  amsterdam.zec
  wizardtest.zec
── zns-verifier: names the chain binds to this address
  wizardtest.zec  Name Note claim at block 4619166, tx 79040c316f5c1cd0…
── verdict ──────────────────────────────────────────────────────────
  FALSE LABEL  amsterdam.zec is NOT this address. On chain it belongs to utest15wkva8zqqqhw…qtpuv3vty7.
```

zns-verifier keeps the privacy of the full-list download and adds the
check. It can sit under any interface (Zingo PC, Zingo mobile, another
wallet, a block explorer) as a verification layer: the interface keeps its
lookup and asks `resolve` or `whois` before it shows a name or sends money.
The crate takes the server's list from any transport (`snapshot_with`):
Nym, HTTPS or a cache.

### In the Zingo wallet

The [zingolib fork](https://github.com/Jasekeee/zingolib/tree/zns-verified-names)
(`zingolib/`, a submodule) adds a `zns` feature to zingolib and a `names`
command to zingo-cli, in small reviewable commits on upstream `dev`
([ZCASH_NAMES.md](zingolib/ZCASH_NAMES.md)):

| Commit | What |
|---|---|
| `NetworkAccess::post` | POST through a fresh Nym exit with the same HTTPS-only, no-fallback rules as `get`. |
| Names checked against the chain | `names sync / resolve / whois / history`; `send` and `quicksend` take a name and refuse on any disagreement. |
| Lookalikes and offline cache | Warning on confusable names, refusal of a squat, cached answers (at most 24 h old) when the sync fails. |
| Changelog | CHANGELOG entries; passes zingolib's `dupes-gate` and `complexity-gate`. |

`names history` labels the addresses you have paid with their names. Each
name comes from the chain registry and is kept only if a forward lookup
resolves it back to that address. The server's list, downloaded once over
Nym (your addresses are never sent), is compared: a name the server attaches
without chain backing is shown apart as `resolver_only`, never as a label.

### Lookalike names

ZNS names are `[a-z0-9]{1,63}`, so Unicode homoglyphs are impossible, but
`a1ice`, `rn`/`m` and one-keystroke typos are not. Two names are confusable
when they share a visual skeleton (`0→o`, `1/i/j→l`, `rn→m`, ...) or, from
four characters, are one edit apart. `resolve` warns, and an unregistered
name gets "did you mean". The wallet refuses to send when a confusable name
bound elsewhere was **claimed earlier**, which is what a squat looks like
(ADR 0005). Real testnet case: `send wizsimtest9b` is refused because
`wizsimtest9` was claimed 3,804 blocks earlier and is bound to another
address.

### Offline cache

Every finished sync records its height and time. `--offline` (and the
wallet, when the sync fails) answers from that cache with "verified to
block N, synced X min ago", and refuses when the cache is older than 24
hours. A cached answer is never compared with a server.

### Cross-check with other lightwalletd servers (`--cross-check`, off by default)

The registry is synced from one lightwalletd server, which could feed
fabricated blocks (see the threat model). With `--cross-check URL` (repeat
it for more servers), after the sync every Name Note transaction the
registry holds is fetched from each server and must exist there, at the same
height, carry the note commitment the registry took from it, and be
byte-identical on every server; each server must also report the registry's
block hash at the verified height. Anything else is a refusal (exit 1, JSON
code `chain_sources_disagree`).

```sh
zns-verifier --network mainnet --cross-check https://zec.rocks:443 \
  --cross-check https://us.zec.stardust.rest:443 verify
# cross-check: 441 Name Note transactions and block 3695828 confirmed by 2 lightwalletd server(s)
```

Checked live on Dec 20: zec.rocks and us.zec.stardust.rest agreed on all 441
mainnet transactions. A server on the wrong chain (testnet.zec.rocks) was
refused. `zcash.mysideoftheweb.com` was refused because it was about 11,000
blocks behind (stuck at 3,684,999): a lagging server is a refusal, not a pass.

## 3. Zcash integration

| Zcash piece | How it is used |
|---|---|
| **Name Notes** (shielded notes to the ZNS registry address, memo `ZNS:<action>:<name>:<ua>:...`) | Trial-decrypted from compact blocks; each note's `rseed` must equal `name_note_rseed(fields, prev)`, which binds the note to its memo. |
| **Unified full viewing key** of the registry | Pinned in the code; the only key this project ever uses. No spending key anywhere. |
| **lightwalletd** (`testnet.zec.rocks`) via [seer-sync](https://crates.io/crates/seer-sync) | Compact blocks and full transactions from the mint birthday to the tip. |
| **[zns-verify](https://docs.rs/zns-verify/0.4.0)** and the **zns-resolver** engine | Two implementations of the admission rules; both judge every claim, update and release. |
| **zingolib / zingo-cli** | `names` command, send by name, names in history; the payment is an ordinary shielded transaction. |
| **Nym mixnet** (zingolib `NetworkAccess`) | The name server's whole list is fetched over Nym; the testnet payment was also transmitted over Nym. |
| **Unified addresses** | What names resolve to; compared exactly with the server's answer. |

### How it works

```mermaid
flowchart LR
    chain[("Zcash chain<br/>via lightwalletd")] -->|compact blocks| sync["seer-sync<br/>trial-decrypts with the<br/>pinned registry viewing key"]
    sync --> checks{"two admission checks<br/>zns-resolver engine<br/>+ zns-verify"}
    checks -->|agree| reg[("local registry<br/>verified to block N")]
    checks -->|disagree| disputed["disputed:<br/>refused"]
    server["ZNS name server"] -.->|"whole list, over Nym<br/>(the name is never sent)"| cmp
    reg --> cmp{"compare"}
    cmp -->|"match"| ok["pay / label<br/>+ lookalike warning"]
    cmp -->|"differ, invented,<br/>hidden, wrong key"| refuse["REFUSED<br/>both answers shown"]
```

1. **Pinned registry identity.** The registry's viewing key (UFVK), address
   and mint birthday are compiled in, copied from
   [zns-resolver `src/main.rs` lines 36–63 @ b5a1ccb](https://github.com/zcashme/zns-resolver/blob/b5a1ccb78eafe4c3b360f98611906d128496bc08/src/main.rs#L36-L63).
   A server's reported key is only compared with them; a different key is
   an alarm.
2. **Chain sync.** [seer-sync](https://crates.io/crates/seer-sync) 0.10 reads
   compact blocks from lightwalletd and trial-decrypts the registry's notes,
   from the mint birthday to the tip.
3. **Two checks per transaction.** Every Name Note transaction is judged by
   the zns-resolver admission engine (vendored, see
   [VENDORED.md](zns-verifier/VENDORED.md)) and by
   [`zns_verify::authorized_transition`](https://docs.rs/zns-verify/0.4.0) on
   the same facts. If they disagree, the name is **disputed** and refused
   (ADR 0002).
4. **Answer and compare.** `resolve` and `whois` answer from the local
   registry. The server's whole list is compared field by field: address,
   txid, height, action, expiry, invented names, hidden names, registry key.
   An unreachable server is not a refusal, because the answer never
   depended on it.

### What is private, and who sees what

| Server | Sees |
|---|---|
| lightwalletd (testnet `testnet.zec.rocks`; mainnet `zec.rocks` and regional mirrors) | Your IP, and that you sync the block range of the ZNS registry. Not which name you look up. |
| ZNS name server, from the wallet | A Nym exit, not your IP; a request for the *whole* list. Not the name or your addresses. |
| ZNS name server, from the CLI with `--resolver` | Your IP; a request for the whole list. Not the name. |
| Chain observers | Nothing new: lookups send no transaction. A payment by name is an ordinary shielded payment. |

### Threat model

| Attacker | Can they redirect a payment? | Why |
|---|---|---|
| ZNS name server operator (malicious, hacked, coerced) | **No**, unless it also controls the lightwalletd server (below) | Answers come from the chain; the server is only compared. |
| Network attacker between wallet and name server | **No** | Same reason. |
| A registrant squatting a lookalike name | **Mostly no** | Warning on every lookalike; refusal when the older lookalike is bound elsewhere. |
| lightwalletd server | **Yes, if the name server agrees with it and `--cross-check` is off.** It can hide or delay blocks, and it can feed fabricated blocks: seer-sync checks that blocks link (`prev_hash`) and that note-tree sizes add up, not proof of work or tree roots; the registry's viewing key is public, so anyone can build Name Notes that decrypt with it; and the note-to-memo binding is a public hash. | Caught when the name server's list disagrees with the fabricated chain: that is a refusal. Not caught if both servers lie the same way. With `--cross-check` (mainnet), a fabricated Name Note is refused unless every cross-check server lies the same way too. |
| Holder of the registry spending key (the mint's TEE) | **Yes** | The registry *is* that key. This tool proves what the registry wrote, not that the mint was honest. |

Out of scope: a compromised device and a malicious build of this tool.

## 4. Installation

Needs `git`, `make`, `python3` and [rustup](https://rustup.rs). The pinned
Rust 1.99 installs itself through `rust-toolchain.toml`. Nothing else: no
keys, no accounts, no funds.

```sh
git clone --recursive https://github.com/Jasekeee/zns-verified-names
cd zns-verified-names
make demo-fast        # builds zns-verifier, then runs the demo
make wallet-build     # optional: builds zingo-cli from the fork (10-20 min the first time)
```

`--recursive` fetches the zingolib fork into `zingolib/`. If you cloned
without it: `git submodule update --init`.

## 5. Running

Testnet, read-only. Three commands from a fresh machine:

```sh
git clone --recursive https://github.com/Jasekeee/zns-verified-names
cd zns-verified-names
make demo-fast
```

`make demo-fast` builds the CLI (a few minutes the first time), then:
1. syncs the testnet name registry from the chain and audits the public
   name server `light.zcash.me/zns-testnet` against it;
2. resolves `amsterdam.zec` from the chain, cross-checked with that server;
3. starts a local lying name server that rebinds the name, and shows the
   refusal.

It starts from a committed registry snapshot and **trusts it up to its block
N** (ADR 0004). `make demo` does the same with nothing trusted but the chain
(3 to 8 minutes).

| Command | What it shows |
|---|---|
| `make demo-video` | The key scene, side by side: what a server-trusting wallet would pay, what the chain says, the refusal; then a false label in payment history. |
| `make wallet-demo` | The same checks inside the Zingo wallet: `names sync / resolve / whois`, and `send` refusing an unregistered name, a squatted lookalike and a typo. Watch-only wallet from the registry's public key. The first wallet build takes 10 to 20 minutes. |
| `make audit-mainnet` | Read-only audit of the mainnet name server against the mainnet chain. |
| `make test` / `make test-wallet` | The crate's tests / the wallet's tests. |

## 6. Testing

```sh
make test           # zns-verifier: 67 tests, no network needed, ~10 s after the build
make test-wallet    # zingo-cli: 231 upstream tests + 1 new; zingolib: 3 new names tests
make demo-fast      # live testnet run
```

Expected results:

| Step | Expected output |
|---|---|
| `make test` | `test result: ok. 64 passed; 0 failed` |
| `make demo-fast`, step 1 | `registry key matches pinned: yes`, `two checks ... 0 disagreements`, `summary N verified, 0 alarms` (N grows as people register names: 27 on Dec 20, 2026) |
| `make demo-fast`, step 2 | the address of `amsterdam` and `verified on chain: amsterdam claim at block 4619166 ...; resolver agrees` |
| `make demo-fast`, step 3 | `REFUSED  the server lied about amsterdam.zec (address). Nothing is sent.`, then the audit: `MISMATCH ["address"]` and `summary N-1 verified, 1 alarms` |
| `make wallet-demo` | `names resolve` JSON with `"resolver": "the resolver's list (fetched over Nym) agrees"` (or "resolver not consulted" if Nym is slow); three `Error: REFUSED: ...` lines for `nobodyhere.zec`, `wizsimtest9b` and `amsterdarn` (`rn` for `m`) |

| Where | What | Result |
|---|---|---|
| `zns-verifier` | 67 tests: 41 vendored engine tests (each admission test is also a two-check differential test), scenario tests on real testnet records (honest, lying, wrong-key and unreachable server; invented and hidden names; disputed record; snapshot tampering; lookalike squat; stale cache; JSON answers, refusals and whois labels), `--cross-check` (a fabricated Name Note, another chain, wrong height, missing note commitment, different bytes on two servers), name and lookalike rules | pass |
| zingolib fork | `zingolib-cli`: 232 tests (231 upstream still pass + 1 new); `zingolib`: 3 new names tests; netutils: 2 new POST tests (one offline, one live through Nym) | pass |
| zingolib fork | `cargo clippy`, `rustfmt`, `dupes-gate` (0 exact, 16 near = ceiling), `complexity-gate` | pass |
| live | full syncs from the mint birthday on testnet and mainnet; a testnet payment by name | see Results |

### Results from real runs

**End-to-end payments by name on testnet**, from zingo-cli built from this
repo. Dec 20, 2026, to `amsterdam.zec`:

```text
$ zingo-cli --chain testnet --server https://testnet.zec.rocks:443 --waitsync \
    quicksend amsterdam.zec 10000 "zns-verifier e2e: paid amsterdam.zec by name, checked on chain"
amsterdam.zec -> utest15wkva8zqqqhw869u6twg3kkwuqx28q70w3al6zln3unmmnz6t9plxnnphl7h2ypdlyz6xvz7d5y9xqzxvaltczmqajhs6kcstrm9qz50jkt8xf2vsc9th0tzmpmdzg7cy0vggmsxuntjszzvuwjgcdlpgp3r7ey3sg6hhwdp2xtsauzner8gzp69phy53pez5027582adqtpuv3vty7
  (verified on chain: claim at block 4619166, tx aedb4598cdf5323a42c717be19520be57726ee41c24605f4dc2e6872891ce77e;
   registry verified to 4764784, live; resolver not consulted: resolver unreachable: fetch: client error (Connect))
{
  "txids": [
    "0c6cc10237798d6ec2bfab260bc505cd307b8c5caf2cc5ad925ff5fe0028a724"
  ],
  "transmissions": [
    {
      "txid": "0c6cc10237798d6ec2bfab260bc505cd307b8c5caf2cc5ad925ff5fe0028a724",
      "over_mixnet": true,
      "destination": "testnet.zec.rocks",
      "rtt_ms": 23782
    }
  ]
}
```

Dec 19, 2026, to `almatymeetup.zec`:

```text
$ zingo-cli --chain testnet --server https://testnet.zec.rocks:443 --waitsync \
    quicksend almatymeetup.zec 10000 "zns-verifier e2e: paid by name, checked on chain"
almatymeetup.zec -> utest1ht8rwfa5jrac5j3yth40n64wlfhm45xnyxhnfgtxv2a6cz2yd3k0cpsupj83qael3zhm7avqtjcrrxkcm378p6xfd5jqav2hzs9d67sc
  (verified on chain: claim at block 4756701, tx 97de0167b6a57471a73c8d2330143183e62cd6133d0a29d0d985ebcbb391042a;
   registry verified to 4763140, live; resolver not consulted: resolver unreachable: no answer within 60s)
{
  "txids": [
    "fe5e909d0524dc1e9cf7ced1ac444e60cd60491e13359bd0b4d30289b24a5467"
  ],
  "transmissions": [
    {
      "txid": "fe5e909d0524dc1e9cf7ced1ac444e60cd60491e13359bd0b4d30289b24a5467",
      "over_mixnet": true,
      "destination": "testnet.zec.rocks",
      "rtt_ms": 44797
    }
  ]
}
```

In both runs the address came from the chain registry. Both times the name
server's list did not arrive over Nym (a 60 s timeout on Dec 19, a failed
mixnet connection on Dec 20), so the wallet said so and paid on the chain's
answer alone; both transactions were sent through the mixnet. Afterwards
`names history` labels each paid address only with names confirmed on chain:
`amsterdam` for the first, `almatymeetup` and `almatyvoter` for the second.

**Audits against the chain:**

| Network | Names | Name server agrees | Name Note transactions judged by both checks | Disagreements |
|---|---|---|---|---|
| testnet, Dec 20, 06:12 UTC (to block 4,764,934) | 27 | 27/27 | 34 | 0 |
| mainnet, Dec 20, 06:30 UTC (to block 3,695,828), with `--cross-check` against zec.rocks and us.zec.stardust.rest: all 441 transactions and the block hash match | 439 | 439/439 | 441 | 0 |

## 7. Limitations

- **Trust in the registry key.** It lives in the mint's TEE (AMD SEV-SNP),
  whose attestation outsiders cannot yet verify
  ([zns-mint #274](https://github.com/zcashme/zns-mint/issues/274)).
- **One lightwalletd per network.** Testnet has one public server. It can
  withhold recent blocks; the answer then shows an older "verified to block N".
- **A malicious lightwalletd can feed fake blocks.** seer-sync does not check
  proof of work or note-tree roots, the registry's viewing key is public, and
  the note-to-memo binding is a public hash, so fabricated Name Notes would be
  accepted. Without `--cross-check` this is caught only when the name
  server's list disagrees (a refusal), not when both servers lie the same way.
- **`--cross-check` works on mainnet only.** On testnet we found no second
  public lightwalletd (only testnet.zec.rocks answers), so the testnet demos
  run without it. It is off by default.
- **`--cross-check` does not catch hiding.** A server that hides a real,
  newer Name Note makes the registry answer with the older record; the other
  servers are only asked about transactions the registry already has. It
  also does not prove the servers have different operators: it is as strong
  as the least related pair you choose. It does not check proof of work or
  note-tree roots either.
- **The stream gets cut.** During long syncs `testnet.zec.rocks` resets the
  stream with HTTP/2 `ENHANCE_YOUR_CALM` (the server's "too many requests"),
  times out, or stalls with no error. The engine restarts from the last
  committed checkpoint (each batch is one SQLite transaction), and a watchdog
  restarts it after 45 s without progress. That costs time, not correctness.
- **Registry sync is not over Nym.** seer-sync opens its own gRPC
  connection. Only the name-server traffic goes over Nym.
- **Nym is slow and sometimes fails.** A list fetch takes tens of seconds and
  can time out. The answer then comes from the chain alone, and says so.
- **Sync time.** Testnet from scratch: 3 min 17 s to 7 min 52 s; mainnet:
  3 min 19 s; `make demo-fast`: about 30 s after the build.
- **Expiry is reported, not enforced**, as in zns-resolver: the mint owns the
  term clock.
- **The fork depends on the crate by path.** An upstream PR would need
  `zns-verifier` published first ([ZCASH_NAMES.md](zingolib/ZCASH_NAMES.md)).

## 8. Findings

### F1. The reference name server and zns-verify disagree on one admission rule

- **What.** An `update` (or release, sale, list, auction, delist) that spends
  the name's live tip **and also a live claim anchor**:
  - [zns-verify 0.4.0 `authorized_transition`](https://github.com/zcashme/zns-verify/blob/9824587172bd4179ea92b7a60866858904cad3a2/src/authority.rs#L40-L44)
    requires such a transaction to reveal "no live anchor", so it rejects it;
  - the zns-resolver engine admits it, by design: its test
    [`an_update_that_also_spends_an_anchor_is_admitted`](https://github.com/zcashme/zns-resolver/blob/b5a1ccb78eafe4c3b360f98611906d128496bc08/src/registry/core.rs#L1923-L1926)
    says "spending the name's tip is the proof the mint made it".
- **How we found it.** Running both checks side by side on every vendored
  admission scenario. This was the only one where they differ.
- **On the real chain.** No such transaction exists yet: both checks agree on
  every Name Note transaction (Dec 20, 2026: testnet 34/34 at block 4,764,934,
  mainnet 441/441 at block 3,695,828).
  The mint spends an anchor only for a claim
  ([zns-mint `main.rs` @ 55f0d12](https://github.com/zcashme/zns-mint/blob/55f0d1227c6ba0a1daf37bd4b60e73107e9634d8/mint/src/main.rs#L949-L965)),
  so such a transaction would mean a mint bug or a leaked registry key.
- **Why it matters.** That is exactly when a verifier is needed. Wallets that
  follow the server would accept the new binding and wallets that use
  zns-verify would not, so the same name would pay different addresses in
  different wallets. We do not pick a side: the record is marked disputed
  and payments to it are refused, with the reason.

## 9. Repository layout and decisions

```text
zns-verifier/   the crate and CLI (library, vendored engine, mock name server, snapshot)
zingolib/       submodule: the zingolib fork with Zcash Names (branch zns-verified-names)
demo/           demo scripts used by the Makefile
docs/adr/       architecture decisions
```

Decisions: [0001 chain is the source of truth](docs/adr/0001-chain-is-the-source-of-truth.md) ·
[0002 two admission checks](docs/adr/0002-two-independent-admission-checks.md) ·
[0003 whole list over Nym](docs/adr/0003-whole-list-over-nym.md) ·
[0004 fast mode](docs/adr/0004-fast-mode-trusts-a-snapshot.md) ·
[0005 lookalikes](docs/adr/0005-lookalike-names.md)

## 10. Licenses and credits

- This repository: MIT OR Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
- The zingolib fork keeps zingolib's MIT license.
- The admission engine is vendored from
  [zcashme/zns-resolver](https://github.com/zcashme/zns-resolver), whose
  Cargo.toml declares MIT OR Apache-2.0 (the repository has no LICENSE
  file). [VENDORED.md](zns-verifier/VENDORED.md) lists what was copied and
  changed.
- Dependencies: seer-sync and zns-verify (MIT), by the ZNS authors.

## 11. AI disclosure

Built for Zcash Build Weekend (Dec 2026).

- **The author** chose the problem, made the design calls (chain as the
  source of truth, refusal on any disagreement, no keys in demos, a fast
  mode that says what it trusts), set up the test wallet, ran the wallet's
  name sync on testnet, authorised the payment by name, and reviewed the
  outputs, README and video.
- **The payment by name** was run by Claude Code in the author's testnet
  wallet, with the author's permission (testnet coins only, no keys printed).
- **Claude Code (Anthropic, Claude Opus 5.5)** wrote most of the code: the
  `zns-verifier` crate, the zingolib commits, the demo scripts, the ADRs,
  this README, and the video (rendered from real terminal outputs, with a
  synthetic voice and music).
- **Codex (OpenAI)** reviewed the design and caught several facts (where
  the pinned constants live, how the resolver binds notes).
- **Vendored code:** the admission engine from zns-resolver, listed file by
  file in [VENDORED.md](zns-verifier/VENDORED.md), under its MIT OR
  Apache-2.0 license.

Every number in this README came from running the code with the commands
above.
