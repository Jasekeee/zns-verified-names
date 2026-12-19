# What is vendored, and what is ours

## Vendored: `src/registry/*`

Source: [zcashme/zns-resolver](https://github.com/zcashme/zns-resolver) at commit
`b5a1ccb78eafe4c3b360f98611906d128496bc08` (2026-12-17).

| Our file | Their file |
|---|---|
| `src/registry/mod.rs` | `src/registry.rs` |
| `src/registry/core.rs` | `src/registry/core.rs` |
| `src/registry/anchor_lineage.rs` | `src/registry/anchor_lineage.rs` |
| `src/registry/nf.rs` | `src/registry/nf.rs` |
| `src/registry/notes.rs` | `src/registry/notes.rs` |
| `src/registry/storage.rs` | `src/registry/storage.rs` |
| `tests/fixtures/canon-vectors-v1.json` | `tests/fixtures/canon-vectors-v1.json` |

License: the zns-resolver `Cargo.toml` declares `license = "MIT OR Apache-2.0"`.
The repository has no LICENSE file at that commit; we rely on the Cargo.toml
declaration and keep their headers. This crate uses the same license expression.

Why vendor instead of depend: zns-resolver is a binary crate (an RPC server),
not a library. Its admission engine is the reference implementation of how a
Name Note becomes a registration; re-implementing it would create a second,
divergent interpretation of the protocol.

### Local changes (all marked `zns-verifier:` in the code)

1. `Db::open` takes the network at runtime instead of the build-time
   `NETWORK` constant (one binary serves mainnet and testnet).
2. `apply_batch` takes the expected network type as an argument, for the same
   reason. The vendored tests pass the test network.
3. Unused read APIs (event log, paging) are kept and their dead-code warnings
   silenced; they are planned for history features.

All 41 vendored unit tests pass; only change 2 touched them (one call site).

### How a Name Note is checked (inherited from zns-resolver)

- Trial-decryption with the pinned registry UFVK (seer-sync).
- Memo parsing with `zns_verify::NameNote::parse`.
- Binding: the note's `rseed` must equal `zns_verify::name_note_rseed(fields, prev)`
  (`notes.rs::binds`), so a memo cannot be paired with an unrelated note. This
  avoids needing the private `g_d`/`pk_d` that `verify_bound_name_note` takes.
- Predecessor: `zns_verify::prev_for` / chain rule against the name's live tip.
- Transition gates (`core.rs`, admission): a claim must spend a live claim
  anchor, spend no live name, and create a successor anchor; every other action
  must spend that name's live tip and no other live name.

These gates are the same rules `zns_verify::authorized_transition` states. The
engine implements them inline over its own anchor lineage; it does not call
that function. We have not yet added a test that runs both side by side
(open item).

## Ours

`src/{lib,name,networks,local,remote,audit,resolve,mock,scenario_tests,main}.rs`,
`src/bin/mock_resolver.rs`, `Makefile`.

- `networks.rs`: registry UFVKs, treasury addresses and mint birthdays copied
  from zns-resolver `src/main.rs` lines 36–63 at the commit above. They are
  compiled in; a resolver's `status.viewing_key` is only compared against them.
- `local.rs`: one-shot sync to the chain tip (seer-sync `run` stopped once the
  checkpoint reaches the tip; restarted from the checkpoint if lightwalletd cuts
  the stream), and lookups by name and by address.
- `audit.rs`, `resolve.rs`: compare a resolver with the chain; refuse on doubt.
- `mock.rs`, `bin/mock_resolver.rs`: honest / evil / wrong-key / down resolver.
