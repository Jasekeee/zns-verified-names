# zns-verifier — Zcash Names you can check against the chain

Wallets resolve a Zcash Name (`alice.zec`) by asking a ZNS resolver server and
sending to whatever address it returns. A wrong, compromised or coerced
resolver can redirect a payment, and nothing in the wallet would notice.

`zns-verifier` removes the resolver from the chain of trust. It rebuilds the
name registry from the blockchain itself, using the registry's published
viewing key, and answers from that. A resolver is consulted only to
cross-check, and any disagreement is a refusal.

> Status: hackathon build (Zcash Build Weekend, Dec 2026). Testnet for
> payments; mainnet only read.

## Why chain verification

Downloading a resolver's whole name list is a good privacy step: the server
cannot see which name you look up. It does not make the answers true. A
wallet that labels payment history or resolves `send alice.zec` from that
list shows whatever the server put in it. A server can be wrong in several
ways: it can be compromised, coerced, stale, or point at another registry.

Here the server rebinds one name (`make demo-video`, real testnet data):

```text
── A wallet that trusts the name server ─────────────────────────────
  pay almatymeetup.zec  →  utest15wkva8zqqqhw…qtpuv3vty7
── zns-verifier: the Zcash chain, checked with the registry's viewing key
  pay almatymeetup.zec  →  utest1ht8rwfa5jrac…2hzs9d67sc
  Name Note claim at block 4756701, tx 97de0167b6a57471…
── verdict ──────────────────────────────────────────────────────────
  REFUSED  the server lied about almatymeetup.zec (address). Nothing is sent.
```

The same lie in a history view (`whois`):

```text
── A wallet that trusts the name server labels it
  almatymeetup.zec
  amsterdam.zec
── zns-verifier: names the chain binds to this address
  amsterdam.zec  Name Note claim at block 4619166, tx aedb4598cdf5323a…
── verdict ──────────────────────────────────────────────────────────
  FALSE LABEL  almatymeetup.zec is NOT this address. On chain it belongs to utest1ht8rwfa5jrac…2hzs9d67sc.
```

zns-verifier keeps the privacy of the full-list download and adds the
check. It can sit under any interface (Zingo PC, Zingo mobile, another
wallet, a block explorer) as a verification layer. The interface keeps its
lookup and asks `resolve` or `whois` before it shows a name or sends money.
The library takes the server's list from any transport (`snapshot_with`),
so the list can come over Nym, HTTPS or a cache.

## Quick start

```sh
make demo          # testnet, no keys, no funds; full rebuild from the mint birthday, about 8 minutes
make demo-fast     # same steps in about 30 seconds; TRUSTS a committed snapshot up to its block N
make demo-video    # the evil-server scene: side-by-side "server says / chain says", about 40 s
```

`make demo-fast` starts from `snapshots/zns-testnet.sqlite`, a registry this
tool built with a full sync (block 4,762,777). It checks the file's sha256,
then syncs from block N+1. The first new block must link to the snapshot's
block hash, or the run refuses. Everything up to N is our claim, not the
chain's: `make demo` rebuilds it from scratch. See
[snapshots/README.md](snapshots/README.md).

The demo does three things:
1. It rebuilds the testnet registry from block 4,619,162 (the mint birthday)
   and audits `light.zcash.me/zns-testnet`.
2. It resolves a name from the chain and cross-checks it with the public resolver.
3. It starts a local *evil* resolver that rebinds that name to another address,
   and shows the refusal.

Commands:

```sh
zns-verifier [--network testnet|mainnet] sync
zns-verifier [--network ...] verify  [--resolver URL] [--json]
zns-verifier [--network ...] resolve NAME [--resolver URL] [--json]
zns-verifier [--network ...] whois UNIFIED_ADDRESS [--resolver URL]
zns-verifier --offline [--max-age-mins 1440] resolve NAME   # no network; cache height and age shown
mock-resolver --mode honest|evil|wrongkey|down [--target NAME] [--port 8090]
```

Exit codes: `0` ok, `1` refusal or alarm, `2` usage or infrastructure error.

## Results so far

| Network | Names | Agree with public resolver | Name transactions judged twice | Disagreements |
|---|---|---|---|---|
| testnet (to block 4,762,777) | 16 | 16/16 | 22 | 0 |
| mainnet (to block 3,693,583) | 439 | 439/439 | 441 | 0 |

## How it works

1. **Pinned registry identity.** The registry's UFVK, treasury address and mint
   birthday for each network are compiled in. They are copied from
   [zns-resolver `src/main.rs` lines 36–63 @ b5a1ccb](https://github.com/zcashme/zns-resolver/blob/b5a1ccb78eafe4c3b360f98611906d128496bc08/src/main.rs#L36-L63).
   A resolver's `status.viewing_key` is only *compared* with them; a different
   key is an alarm.
2. **Chain sync.** [seer-sync](https://crates.io/crates/seer-sync) 0.10 reads
   compact blocks and transactions from lightwalletd and trial-decrypts the
   registry's notes with the viewing key, from the mint birthday to the tip.
3. **Admission, checked two ways.** Every transaction carrying a Name Note is
   judged by:
   - the zns-resolver admission engine (vendored, see [VENDORED.md](VENDORED.md)):
     memo parse, `rseed == name_note_rseed(fields, prev)` binding, predecessor
     chain, and the spend gates (a claim spends a live anchor; every other
     action spends that name's live tip); and
   - [`zns_verify::authorized_transition`](https://docs.rs/zns-verify/0.4.0),
     on the same facts.

   Both verdicts are stored. A record whose transaction they disagree on is
   **disputed**: `resolve` refuses it and `verify` lists it.
4. **Answer.** `resolve` answers from this local registry only. With
   `--resolver`, it downloads the resolver's *full* list, so the name being
   looked up is never sent, and refuses if:
   - the resolver indexes another registry key;
   - it serves a different address, txid, height, action or expiry;
   - it invents a name the chain does not back;
   - it hides one the chain has.

   An unreachable resolver is not a refusal: the chain answer does not depend
   on it.

## Lookalike names

Names are `[a-z0-9]{1,63}`, so there are no Unicode homoglyphs. The
confusions left are digit-for-letter swaps (`a1ice`), letter pairs that
render as one letter (`rn` and `m`), and one-keystroke typos.

`resolve` warns about every registered name that is confusable with the one
asked for and bound to a different address. Two names are confusable when
they have the same visual skeleton (`0→o`, `1/i/j→l`, `rn→m`, and so on) or,
for names of four or more characters, are one edit apart. An unregistered
name gets a "did you mean" list.

The wallet goes one step further. It refuses to send to a name when a
lookalike was **claimed earlier**, because that is what a squat looks like.
The claim height comes from the chain's event history, so a later address
update does not reset it. The user can still pay that name by pasting its
address.

Real testnet example: `wizsimtest9b` (claimed at 4,662,994) is one edit from
`wizsimtest9` (claimed at 4,659,190), and the two are bound to different
addresses. `send wizsimtest9b` is refused; `send wizsimtest9` warns.

## Offline cache

Every finished sync records its height and time. `--offline` answers from
that cache with no network at all. It prints "verified to block N, synced X
min ago", and it refuses when the cache is older than `--max-age-mins`
(default 24 h). The wallet does the same automatically when the registry
sync fails. It does not consult the resolver on a cached answer.

## Findings

### F1. The reference resolver and zns-verify disagree on one admission rule

- **What.** The rules differ when an `update` (or release, sale, list, auction,
  delist) transaction spends the name's live tip **and also a live claim anchor**:
  - [zns-verify 0.4.0 `authorized_transition`](https://github.com/zcashme/zns-verify/blob/9824587172bd4179ea92b7a60866858904cad3a2/src/authority.rs#L40-L44)
    requires such a transaction to reveal "no live anchor", so it rejects it.
  - The zns-resolver engine admits it, by design: its test
    [`an_update_that_also_spends_an_anchor_is_admitted`](https://github.com/zcashme/zns-resolver/blob/b5a1ccb78eafe4c3b360f98611906d128496bc08/src/registry/core.rs#L1923-L1926)
    says "spending the name's tip is the proof the mint made it".
- **How we found it.** We ran both checks side by side on every vendored
  admission scenario; this was the only one where they differ.
- **On the real chain.** No such transaction exists so far. Both checks gave the same
  verdict on every Name Note transaction: 22 of 22 on testnet and 441 of 441
  on mainnet (Dec 19, 2026). The mint only spends an anchor for a claim
  ([zns-mint `main.rs` @ 55f0d12](https://github.com/zcashme/zns-mint/blob/55f0d1227c6ba0a1daf37bd4b60e73107e9634d8/mint/src/main.rs#L949-L965)),
  so such a transaction would mean a mint bug or a leaked registry spending key.
- **Why it matters.** That is exactly the situation a verifier exists for.
  Wallets that trust the resolver would follow the new binding; a wallet using
  zns-verify's rule would not. Two clients would then send the same name's
  payments to different addresses. We do not pick a side: the record is
  marked disputed and payments to it are refused, with the reason shown.
- **Tests.** `an_update_that_also_spends_an_anchor_is_admitted` (records the
  disagreement) and `a_record_the_two_checks_disagree_on_is_refused`. Every
  other admission test fails if the two checks ever disagree.

## Threat model

| Attacker | Can they redirect a payment? | Why |
|---|---|---|
| ZNS resolver operator (malicious, hacked, coerced) | **No** | Answers come from the chain; the resolver is only compared. |
| Network attacker between wallet and resolver | **No** | Same reason. |
| lightwalletd server | Can hide or delay blocks (stale answer, shown with its height); cannot forge Name Notes | Notes must decrypt with the registry key and bind to their memo. |
| Holder of the registry spending key (the mint's TEE) | **Yes** | The registry *is* that key. This tool proves what the registry wrote, not that the mint was honest. |

Out of scope: a compromised device, a malicious build of this tool, and
lookalike names (planned: `a1ice` vs `alice` warning).

## What each server sees

| Server | Sees |
|---|---|
| lightwalletd (`testnet.zec.rocks`; mainnet: first reachable of `zec.rocks`, `na.`/`eu.`/`ap.zec.rocks`) | Your IP; that you sync the block range of the ZNS registry. Not which name you look up. |
| ZNS resolver (only with `--resolver`) | Your IP; a request for the *whole* name list. Not which name you look up. |
| Mempool / chain observers | Nothing from this tool: it never sends a transaction. |

## Limitations

- **Trust in the registry key.** The registry key lives in the mint's TEE (AMD
  SEV-SNP). Outsiders cannot yet verify its attestation
  ([zns-mint #274](https://github.com/zcashme/zns-mint/issues/274)). See the
  threat model.
- **One lightwalletd per network.** The testnet has a single public server.
  It can withhold recent blocks; the answer then shows an older "verified to
  block N".
- **The lightwalletd stream gets cut.** During long syncs `testnet.zec.rocks`
  resets the stream with HTTP/2 `ENHANCE_YOUR_CALM` (the server's "too many
  requests") or times out. We restart the sync engine from the last committed
  checkpoint (each batch is one SQLite transaction), so no block is skipped or
  applied twice. It costs time, not correctness.
  The stream can also stall with no error at all: on Dec 19 a wallet sync
  sat at block 4,711,956 for ten minutes. A watchdog now restarts the
  engine from the checkpoint after 45 s without a committed batch.
- **Sync is not over Nym.** seer-sync opens its own gRPC connection; routing
  it through a mixnet is future work.
- **Sync time.** A from-scratch testnet sync took between 3 min 17 s and
  7 min 52 s (Dec 19, 2026, depending on stream resets). Mainnet: 3 min 19 s. `make demo-fast` took
  27 s, but it trusts the snapshot up to its block.
- **Expiry is not enforced.** As in zns-resolver, the mint owns the term clock.
  We report `expires_at`, but we do not judge it.

## Tests

```sh
make test
```

55 tests:
- 41 vendored engine tests; each admission test is also a two-check
  differential test.
- 2 name-normalization tests.
- 12 scenario tests: an honest, evil, wrong-key and down resolver; an invented
  name; a hidden name; unregistered and unsynced names; a pending record; a
  wrong-network database; the pinned keys; a disputed record.

The scenario tests use real testnet records and need no network.

## Licenses and credits

- This crate: MIT OR Apache-2.0.
- The admission engine is vendored from
  [zcashme/zns-resolver](https://github.com/zcashme/zns-resolver). Its
  Cargo.toml declares MIT OR Apache-2.0; the repository has no LICENSE file.
- Dependencies: seer-sync and zns-verify (MIT).

[VENDORED.md](VENDORED.md) lists exactly what was copied and changed.

## AI disclosure

Built by a non-developer with AI assistants: Claude Code (Anthropic) wrote most
of the code and docs, and Codex (OpenAI) reviewed. Every result in this README
came from running the code; the commands are above.
