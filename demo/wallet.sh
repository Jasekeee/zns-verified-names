#!/usr/bin/env bash
# Zcash Names inside the Zingo wallet (zingo-cli from the zingolib fork).
# Testnet. Watch-only wallet made from the ZNS registry's PUBLIC viewing key:
# no seed, no spending key, no funds. Nothing here can move money.
#   demo/wallet.sh          FAST MODE: start from the committed snapshot (trusted up to its block N)
#   FULL=1 demo/wallet.sh   rebuild the name registry from the mint birthday (3–8 min)
set -u
cd "$(dirname "$0")/.."
ROOT="$PWD"
CLI="$ROOT/zingolib/target/release/zingolib-cli"
DIR="$ROOT/.run/wallet-demo"
SNAP="$ROOT/zns-verifier/snapshots/zns-testnet.sqlite"
[ -x "$CLI" ] || { echo "build the wallet first: make wallet-build"; exit 2; }

# The registry's viewing key is public and pinned in the crate.
UFVK="$(python3 -I -c 'import re,sys; print(re.findall(r"\"(uviewtest1[0-9a-z]+)\"", open(sys.argv[1]).read())[0])' "$ROOT/zns-verifier/src/networks.rs")"

z() {
  "$CLI" --chain testnet --nosync --online --server https://testnet.zec.rocks:443 --data-dir "$DIR" "$@" 2>&1 \
    | grep -vE 'working \(|[Ss]ave task|quit successfully|Launching'
}
step() { printf '\n\033[1;36m== %s\033[0m\n' "$1"; }

if [ ! -f "$DIR/zingo-wallet.dat" ]; then
  mkdir -p "$DIR"
  step "Create a watch-only testnet wallet from the registry's public viewing key"
  z --viewkey "$UFVK" --birthday 4762700 birthday
fi

if [ "${FULL:-0}" != "1" ] && [ ! -f "$DIR/zns-testnet.sqlite" ]; then
  step "FAST MODE: seed the wallet's name registry with the committed snapshot (trusted up to its block N; FULL=1 rebuilds from scratch)"
  sha="$(shasum -a 256 "$SNAP" | cut -d' ' -f1)"
  [ "$sha" = "$(cat "$ROOT/zns-verifier/snapshots/zns-testnet.sha256")" ] || { echo "snapshot sha256 mismatch; refusing"; exit 1; }
  cp "$SNAP" "$DIR/zns-testnet.sqlite"
fi

step "1. names sync: verify the registry from the chain up to the tip"
z names sync

step "2. names resolve almatymeetup.zec: chain answer, cross-checked with the resolver's full list fetched over Nym"
z names resolve almatymeetup.zec

step "3. names whois: which names does the chain bind to this address?"
z names whois utest1ht8rwfa5jrac5j3yth40n64wlfhm45xnyxhnfgtxv2a6cz2yd3k0cpsupj83qael3zhm7avqtjcrrxkcm378p6xfd5jqav2hzs9d67sc

step "4. send to a name nobody registered"
z send nobodyhere.zec 1000

step "5. send to a lookalike of a name claimed earlier (a squat)"
z send wizsimtest9b 1000

step "6. send to a typo of a real name"
z send a1matymeetup 1000

printf '\nThe watch-only wallet cannot spend. A real testnet payment by name is in README.md (Results).\n'
