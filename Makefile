.PHONY: build run test fmt check clippy clean all

all: fmt clippy test build

build:
	cargo build

run:
	cargo run

test:
	cargo test

fmt:
	cargo fmt

check:
	cargo fmt --check
	cargo check

clippy:
	cargo clippy -- -D warnings

clean:
	cargo clean
