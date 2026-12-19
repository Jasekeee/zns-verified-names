# ADR 0005: Warn on lookalike names; refuse when an older lookalike is bound elsewhere

Status: accepted (Dec 19, 2026)

## Context

A chain-verified name can still be the wrong name. ZNS names are
`[a-z0-9]{1,63}`, so Unicode homoglyphs are impossible, but `a1ice`,
`rn`/`m` and one-keystroke typos are not.

## Decision

- Two names are confusable when they share a visual skeleton (`0→o`,
  `1/i/j→l`, `3→e`, `5→s`, `rn→m`, `vv→w`, `cl→d`, ...) or, for names of four
  or more characters, are one edit apart (optimal string alignment).
- `resolve` warns about every confusable registered name bound to a
  different address. An unregistered name gets "did you mean".
- The wallet refuses to send to a name when a confusable name bound
  elsewhere was **claimed earlier** on chain. That is the shape of a squat.
  The claim height comes from the chain's event history, so updating an
  address does not reset it. Paying by pasting the address still works.

## Consequences

- On testnet, `send wizsimtest9b` is refused (one edit from `wizsimtest9`,
  claimed 3,804 blocks earlier, bound elsewhere). `send wizsimtest9` only
  warns.
- Legitimate near-twins owned by the same address do not warn.
- The rule can refuse an honest late registrant. The refusal says how to pay
  anyway.
