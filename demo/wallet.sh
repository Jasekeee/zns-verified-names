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

step "2. names resolve amsterdam.zec: chain answer, cross-checked with the resolver's full list fetched over Nym"
z names resolve amsterdam.zec

step "3. names whois: which names does the chain bind to this address?"
z names whois utest15wkva8zqqqhw869u6twg3kkwuqx28q70w3al6zln3unmmnz6t9plxnnphl7h2ypdlyz6xvz7d5y9xqzxvaltczmqajhs6kcstrm9qz50jkt8xf2vsc9th0tzmpmdzg7cy0vggmsxuntjszzvuwjgcdlpgp3r7ey3sg6hhwdp2xtsauzner8gzp69phy53pez5027582adqtpuv3vty7

step "4. send to a name nobody registered"
z send nobodyhere.zec 1000

step "5. send to a lookalike of a name claimed earlier (a squat)"
z send wizsimtest9b 1000

step "6. send to a lookalike spelling of a real name (rn for m)"
z send amsterdarn 1000

printf '\nThe watch-only wallet cannot spend. A real testnet payment by name is in README.md (Results).\n'
