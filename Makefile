# zns-verified-names: Zcash Names checked against the chain.
# Testnet demos are read-only: no keys, no funds, nothing is sent.
.DEFAULT_GOAL := help
CRATE := $(MAKE) --no-print-directory -C zns-verifier

.PHONY: help demo-fast demo demo-video wallet-build wallet-demo test test-wallet audit-mainnet clean

help:
	@echo "make demo-fast      ~1 min   testnet: audit the public name server, resolve, the lying-server refusal"
	@echo "                             (starts from a committed snapshot it trusts up to block N)"
	@echo "make demo           3-8 min  the same, rebuilding the registry from the mint birthday: trusts only the chain"
	@echo "make demo-video     ~40 s    the key scene: a lying name server side by side with the chain"
	@echo "make wallet-demo             the same checks inside the Zingo wallet (first wallet build: 10-20 min)"
	@echo "make test                    crate tests; make test-wallet also runs the wallet's tests"
	@echo "make audit-mainnet  ~4 min   read-only audit of the mainnet name server against the mainnet chain"

demo-fast:
	@$(CRATE) demo-fast

demo:
	@$(CRATE) demo

demo-video:
	@$(CRATE) demo-video

wallet-build:
	cd zingolib && cargo build --release -p zingolib-cli

wallet-demo: wallet-build
	demo/wallet.sh

test:
	@$(CRATE) test

test-wallet:
	cd zingolib && cargo test -p zingolib --features zns names && cargo test -p zingolib-cli --lib

audit-mainnet:
	@$(CRATE) verify NET=mainnet

clean:
	@$(CRATE) clean
	rm -rf .run
