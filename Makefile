.PHONY: build build-minimal check test package-extension

build:
	cargo build --workspace --release --features chromium
	pnpm --dir packages/focus-chrome-extension build

build-minimal:
	cargo build --workspace --release

test:
	cargo test --workspace
	cargo test --workspace --features chromium
	node --test packages/focus-tui/assets/chromium/blocked-page/__tests__/*.spec.js
	pnpm --dir packages/focus-chrome-extension test

check:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo clippy --workspace --all-targets --features chromium -- -D warnings
	$(MAKE) test

package-extension:
	pnpm --dir packages/focus-chrome-extension zip
