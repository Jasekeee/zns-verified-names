# zns-verifier — one-command demo. No keys, no funds: everything here is read-only.
NET ?= testnet
DB  ?= .run/zns-$(NET).sqlite
BIN := target/release
NAME ?= almatymeetup

.PHONY: build test demo demo-fast demo-video verify clean
build:
	cargo build --release

test:
	cargo test

verify: build
	@mkdir -p .run
	$(BIN)/zns-verifier --network $(NET) --db $(DB) verify

# 1) rebuild the registry from the chain, 2) audit the public resolver,
# 3) start an evil resolver that rebinds $(NAME) and show the refusal.
demo: build
	@mkdir -p .run
	@echo "== 1. Rebuild the $(NET) name registry from the chain (pinned registry key) and audit the public resolver"
	$(BIN)/zns-verifier --network $(NET) --db $(DB) verify
	@echo "== 2. Resolve $(NAME) from the chain, cross-checked with the public resolver"
	$(BIN)/zns-verifier --network $(NET) --db $(DB) --no-sync resolve $(NAME).zec --resolver https://light.zcash.me/zns-testnet
	@echo "== 3. An evil resolver rebinds $(NAME) to another address"
	@../demo/start-mock.sh $(BIN) .run evil $(NAME) 8090
	$(BIN)/zns-verifier --network $(NET) --db $(DB) --no-sync resolve $(NAME).zec --resolver http://127.0.0.1:8090 || echo "   -> exit code $$?: refused, as expected"
	$(BIN)/zns-verifier --network $(NET) --db $(DB) --no-sync verify --resolver http://127.0.0.1:8090 || echo "   -> exit code $$?: refused, as expected"
	@kill `cat .run/mock.pid` 2>/dev/null; rm -f .run/mock.pid

# Same steps, starting from the committed testnet snapshot instead of the mint
# birthday. FAST MODE TRUSTS THE SNAPSHOT UP TO ITS BLOCK N (see
# snapshots/README.md); blocks after N are verified from the chain.
SNAP     := snapshots/zns-testnet.sqlite
SNAP_SHA := $(shell cat snapshots/zns-testnet.sha256)
FAST_DB  := .run/fast-testnet.sqlite
FAST     := $(BIN)/zns-verifier --network testnet --db $(FAST_DB)
demo-fast: build
	@mkdir -p .run
	@echo "== 1. FAST MODE: start from the snapshot (trusted up to its block N), verify from N+1 to the tip, audit the public resolver"
	$(FAST) --snapshot $(SNAP) --snapshot-sha256 $(SNAP_SHA) verify
	@echo "== 2. Resolve $(NAME) from the chain, cross-checked with the public resolver"
	$(FAST) --no-sync resolve $(NAME).zec --resolver https://light.zcash.me/zns-testnet
	@echo "== 3. An evil resolver rebinds $(NAME) to another address"
	@../demo/start-mock.sh $(BIN) .run evil $(NAME) 8090
	$(FAST) --no-sync resolve $(NAME).zec --resolver http://127.0.0.1:8090 || echo "   -> exit code $$?: refused, as expected"
	$(FAST) --no-sync verify --resolver http://127.0.0.1:8090 || echo "   -> exit code $$?: refused, as expected"
	@kill `cat .run/mock.pid` 2>/dev/null; rm -f .run/mock.pid
	@echo "FAST MODE trusted the snapshot up to its block N. Run 'make demo' to rebuild from the mint birthday."

# The video's key scene: an evil name server, and the refusal. About 40 s.
demo-video: build
	../demo/evil-server.sh

clean:
	rm -rf .run
