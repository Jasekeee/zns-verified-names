# ADR 0002: Every Name Note transaction is judged by two independent checks

Status: accepted (Dec 19, 2026)

## Context

Deciding whether a Name Note transaction is a legitimate claim, update or
release is the core of ZNS. Two implementations exist: the admission engine
inside zns-resolver (the reference server) and the `zns-verify` crate's
`authorized_transition`. Writing a third would add a third opinion and new
bugs.

## Decision

Vendor the zns-resolver engine (MIT OR Apache-2.0, listed in VENDORED.md)
and, at every admission decision, also build a `zns_verify::Transition` from
the same facts and record both verdicts. A record whose transaction the two
disagree on is **disputed**: `resolve` and `send` refuse it and say why.

## Consequences

- The tests turn into differential tests: every vendored admission test
  fails if the two checks ever disagree, except the one case they are known
  to disagree on (README, Findings F1).
- On the real chains both checks agree on every Name Note transaction to
  date (testnet 22/22, mainnet 441/441 on Dec 19, 2026).
- We do not pick a winner when they differ. A disputed name cannot be paid
  by name until the ZNS authors settle the rule.
