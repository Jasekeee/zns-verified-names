# ADR 0003: Fetch the whole name list over Nym; never send the name looked up

Status: accepted (Dec 19, 2026)

## Context

Asking a server "resolve alice" tells it who you are about to pay. The Zingo
challenge asks for private lookups, and zingolib already routes some traffic
through the Nym mixnet with `NetworkAccess::get`. The name server speaks
JSON-RPC over POST.

## Decision

- Add `NetworkAccess::post` to zingolib's netutils, with the same rules as
  `get`: HTTPS only, a fresh Nym exit per request, no fallback to a direct
  connection.
- The wallet downloads the server's whole list (`status`, then paged `resolve` calls with no name filter) and
  compares locally. The name being looked up and the addresses in the
  wallet's history are never sent.
- With the mixnet off, the server is not consulted at all; the chain answer
  stands alone and the output says so.
- The crate takes the list from any transport (`snapshot_with`), so the CLI
  can use plain HTTPS and the wallet can use Nym.

## Consequences

- Reverse lookup (names in the payment history) works offline after one
  download, and is confirmed by a forward lookup on the chain registry.
- A list fetch over Nym takes tens of seconds and sometimes times out; the
  answer then comes from the chain with "resolver not consulted".
- The registry sync itself still goes to lightwalletd directly, like the
  wallet's own sync. That is a stated limitation.
