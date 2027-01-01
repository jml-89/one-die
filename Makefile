.PHONY: help setup ci check arch golden fmt fmt-check test clippy clippy-native clippy-wasm doc build serve

help: ## Show available targets
	@grep -E '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-15s %s\n", $$1, $$2}'

setup: ## Install local CI prerequisites (rustfmt, clippy, wasm32 target, trunk)
	@./scripts/ci.sh setup

ci: ## Run full remote CI suite locally (fmt-check, test, clippy, doc, release build)
	@./scripts/ci.sh all

check: ## Run all format, test, Clippy, and rustdoc checks without the release WASM build
	@./scripts/ci.sh check

arch: ## Check crate boundaries and file-size limits against architecture.toml (CI step)
	@./scripts/ci.sh arch

golden: ## Prove a refactor is behavior-preserving vs a base ref (make golden BASE=origin/main [MODE=values])
	@./scripts/golden.sh $(or $(BASE),origin/main) $(or $(MODE),exact)

fmt: ## Auto-format all Rust code
	@./scripts/ci.sh fmt

fmt-check: ## Check formatting (CI step)
	@./scripts/ci.sh fmt-check

test: ## Run unit tests (CI step)
	@./scripts/ci.sh test

clippy: ## Run Clippy for both native and wasm32 targets
	@./scripts/ci.sh clippy

clippy-native: ## Run Clippy for native targets (CI step)
	@./scripts/ci.sh clippy-native

clippy-wasm: ## Run Clippy for wasm32-unknown-unknown (CI step)
	@./scripts/ci.sh clippy-wasm

doc: ## Check rustdoc warnings for native and wasm32 targets (CI step)
	@./scripts/ci.sh doc

build: ## Build release WASM bundle with Trunk (CI step)
	@./scripts/ci.sh build

serve: ## Start local Trunk dev server
	@trunk serve
