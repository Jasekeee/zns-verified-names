# zns-verifier — one-command demo. No keys, no funds: everything here is read-only.
NET ?= testnet
DB  ?= .run/zns-$(NET).sqlite
BIN := target/release
NAME ?= almatymeetup

.PHONY: build test demo verify clean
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
	@$(BIN)/mock-resolver --mode evil --target $(NAME) --port 8090 & echo $$! > .run/mock.pid; sleep 4
	-$(BIN)/zns-verifier --network $(NET) --db $(DB) --no-sync resolve $(NAME).zec --resolver http://127.0.0.1:8090
	-$(BIN)/zns-verifier --network $(NET) --db $(DB) --no-sync verify --resolver http://127.0.0.1:8090
	@kill `cat .run/mock.pid` 2>/dev/null; rm -f .run/mock.pid

clean:
	rm -rf .run
