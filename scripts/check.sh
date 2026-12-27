#!/bin/sh
# Run from any directory. The host and embedded build use the same sources.
set -eu
cd "$(dirname "$0")/.."
cargo +stable fmt --all -- --check
cargo +stable clippy --workspace --all-targets --locked -- -D warnings
cargo +stable test --workspace --locked
cargo +stable build --workspace --lib --release --locked --target riscv32imc-unknown-none-elf
cargo +stable run --locked --example trace
cargo +stable run --locked --example hammer
