.PHONY: build check test package-extension

build:
	cargo build --workspace --release
	pnpm --dir packages/focus-chrome-extension build

test:
	cargo test --workspace
	pnpm --dir packages/focus-chrome-extension test

check:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	$(MAKE) test

package-extension:
	pnpm --dir packages/focus-chrome-extension zip
