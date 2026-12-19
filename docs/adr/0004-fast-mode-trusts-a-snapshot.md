# ADR 0004: A fast mode that trusts a snapshot up to block N, and says so

Status: accepted (Dec 19, 2026)

## Context

Rebuilding the testnet registry from the mint birthday takes 3 to 8 minutes,
mostly because the public lightwalletd cuts long streams. A judge or a new
user wants to see the result in under a minute.

## Decision

Ship one registry database built by a full sync (`snapshots/`) with its
sha256. `--snapshot` (and `make demo-fast`):

1. checks the file's sha256, or refuses;
2. syncs from block N+1, and the first new block must link to the
   snapshot's block hash, or it refuses ("snapshot does not connect to the
   chain");
3. prints a FAST MODE banner saying what is trusted.

A reorg that would rewind below N is a refusal, not a silent rewind.

## Consequences

- Fast mode trusts our snapshot for everything up to N. `make demo` trusts
  only the chain. The README and every fast-mode run say which is which.
- A tampered snapshot is caught by the hash, and a snapshot from another
  chain or fork is caught by the block-hash link.
