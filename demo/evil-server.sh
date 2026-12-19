#!/usr/bin/env bash
# The video's key scene: a name server lies, a wallet that trusts it would be
# fooled, zns-verifier refuses. Testnet, read-only, no keys.
# Usage: demo/video.sh            (DEMO_PAUSE=seconds between scenes, default 3)
set -u
cd "$(dirname "$0")/../zns-verifier"
BIN=target/release
PAUSE="${DEMO_PAUSE:-3}"
NAME="${NAME:-almatymeetup}"
DB=.run/video-testnet.sqlite
SNAP=snapshots/zns-testnet.sqlite
SHA="$(cat snapshots/zns-testnet.sha256)"
PUBLIC=https://light.zcash.me/zns-testnet
EVIL=http://127.0.0.1:8090
export FORCE_COLOR=1
mkdir -p .run

scene() { printf '\n\033[1;36m▶ %s\033[0m\n' "$1"; sleep "$PAUSE"; }

scene "1. Rebuild the testnet name registry from the chain (fast mode: snapshot to block N, then verified to the tip)"
$BIN/zns-verifier --db "$DB" --snapshot "$SNAP" --snapshot-sha256 "$SHA" verify --resolver "$PUBLIC" 2>&1 \
  | grep -E 'FAST MODE|registry verified|key matches|two checks|summary'

scene "2. Today the public name server tells the truth: $NAME.zec"
$BIN/zns-verifier --db "$DB" --no-sync resolve "$NAME.zec" --resolver "$PUBLIC" 2>&1

scene "3. Now the name server is compromised: it rebinds $NAME.zec to another address"
trap 'kill "$(cat .run/mock.pid 2>/dev/null)" 2>/dev/null' EXIT
../demo/start-mock.sh "$BIN" .run evil "$NAME" 8090 || exit 1

scene "4. Paying $NAME.zec"
$BIN/zns-verifier --db "$DB" --no-sync resolve "$NAME.zec" --resolver "$EVIL" 2>&1

EVIL_ADDR="$($BIN/zns-verifier --db "$DB" --no-sync verify --resolver "$EVIL" --json 2>/dev/null \
  | python3 -I -c 'import json,sys; r=json.load(sys.stdin); print(next(e["resolver"]["address"] for e in r["entries"] if e["status"]=="mismatch"))')"

scene "5. Labelling payment history: who is this address?"
$BIN/zns-verifier --db "$DB" --no-sync whois "$EVIL_ADDR" --resolver "$EVIL" 2>&1

scene "6. Full audit of the compromised server against the chain"
$BIN/zns-verifier --db "$DB" --no-sync verify --resolver "$EVIL" 2>&1 | grep -vE ' verified$'
