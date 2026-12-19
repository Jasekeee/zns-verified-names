# ADR 0001: The chain is the source of truth; the name server is only compared

Status: accepted (Dec 19, 2026)

## Context

A ZNS name server (resolver) answers "which address is `alice`?" from its
own index of the registry. Every wallet that asks it trusts its operator,
its hosting and its TLS. A wrong answer sends money to the wrong address,
and the user cannot tell.

The registry itself is public in a narrow sense: Name Notes are shielded
notes to one registry address, and the registry publishes its unified full
viewing key (UFVK) so anyone can decrypt them.

## Decision

The client rebuilds the registry from the chain with the pinned registry
UFVK and answers only from that local copy. A name server, when reachable,
is downloaded in full and compared field by field (address, txid, height,
action, expiry; invented and hidden names). Any difference is a refusal.
An unreachable server is not a refusal, because the answer never depended
on it.

The registry's UFVK, address and mint birthday are compiled in, copied from
zns-resolver `src/main.rs` at a fixed commit. A server's reported key is only
compared with them.

## Consequences

- The name server drops out of the chain of trust. The holder of the
  registry spending key (the mint) and the lightwalletd server's ability to
  withhold blocks remain; both are stated in the README threat model.
- The first sync costs minutes, not milliseconds (ADR 0004).
- A wallet can show "verified to block N" for every answer.
