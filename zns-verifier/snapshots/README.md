# Registry snapshots (fast mode only)

`zns-testnet.sqlite` is the chain-derived testnet registry this tool built
with a full sync from the mint birthday (block 4,619,162) on 2026-12-19.

| Field | Value |
|---|---|
| Synced to block | 4,762,777 |
| Block hash at 4,762,777 | `00000fbf920666ab4d4bd06c4fe73cd049d9cd3d6b09c0f2658dbc52f52f15c0` |
| sha256 of the file | see `zns-testnet.sha256` |
| Names | 16 |
| Name Note transactions judged by both checks | 22 (0 disagreements) |

`make demo-fast` trusts this file up to block 4,762,777. It checks the
sha256, then syncs from block 4,762,778. seer-sync requires that block to
link to the stored hash; if it does not, the run refuses with
"snapshot ... does not connect to the chain" instead of re-deriving.

To check the snapshot itself, run `make demo` (full rebuild, about 8
minutes) and compare the name list and txids it prints.

To regenerate: `zns-verifier --db fresh.sqlite sync`, then
`sqlite3 fresh.sqlite "VACUUM INTO 'zns-testnet.sqlite'"` and update the sha256.
