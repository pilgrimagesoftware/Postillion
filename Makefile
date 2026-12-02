.PHONY: all build test lint fmt fmt-check clean

RUSTFMT_NIGHTLY ?= nightly-2026-09-21

all: lint test build

build:
	cargo build

test:
	cargo test

lint: fmt-check
	cargo clippy --all-targets -- -D warnings

fmt:
	RUSTUP_TOOLCHAIN=$(RUSTFMT_NIGHTLY) cargo fmt

fmt-check:
	RUSTUP_TOOLCHAIN=$(RUSTFMT_NIGHTLY) cargo fmt -- --check

clean:
	cargo clean
