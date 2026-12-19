#!/usr/bin/env bash
# Start the local mock name server and wait until it is listening.
# It first downloads the real testnet name server's list, which can take a
# while on a slow network, so a fixed sleep is not enough.
# Usage: demo/start-mock.sh BIN_DIR RUN_DIR MODE TARGET PORT
set -u
BIN="$1"; RUN="$2"; MODE="$3"; TARGET="$4"; PORT="$5"
mkdir -p "$RUN"
LOG="$RUN/mock.log"
"$BIN/mock-resolver" --mode "$MODE" --target "$TARGET" --port "$PORT" > "$LOG" 2>&1 &
echo $! > "$RUN/mock.pid"
for _ in $(seq 1 120); do
  if grep -q "on http://" "$LOG" 2>/dev/null; then
    exit 0
  fi
  if ! kill -0 "$(cat "$RUN/mock.pid")" 2>/dev/null; then
    echo "mock name server failed to start:"; cat "$LOG"; exit 1
  fi
  sleep 0.5
done
echo "mock name server did not start within 60 s:"; cat "$LOG"; exit 1
