# Kovka

Kovka is an experiment in systems programming for engineers working with AI agents. The goal is to review a small, explicit behavior contract, let an agent implement it and check the implementation independently. Engineers should still be able to inspect and change low-level operations.

**Status** — early research. This workspace contains a runnable Rust reference model. The Kovka language, compiler and verifier are in design.

## Start with a counterexample

A relay should turn on for five seconds. Its 32-bit millisecond clock starts a pulse at `0xfffffff0`, just before rollover. The computed deadline is `0x00001378`. A comparison of the raw timestamps says the pulse has already ended one millisecond later.

The [reference model](experiments/relay-timer/src/lib.rs) compares elapsed time using wrapping subtraction. The [tests](experiments/relay-timer/tests/contract.rs) reproduce the failure, exercise the expiry boundary and check how repeated START events work.

Run on a host with stable Rust and Cargo. The example uses simulated timestamps and drives no hardware.

```sh
cargo test --workspace --locked
cargo run --example trace --locked
```

| Elapsed | Clock | Event | Logical output |
| ---: | --- | --- | --- |
| 0 ms | `0xfffffff0` | Start | ON |
| 1 ms | `0xfffffff1` | Tick | ON |
| 4,000 ms | `0x00000f90` | Start | ON |
| 4,999 ms | `0x00001377` | Tick | ON |
| 5,000 ms | `0x00001378` | Tick | OFF |

The choice to ignore a repeated START during a pulse is a **draft policy**. [CTR-001](https://github.com/bimawa/Kovka-Research/blob/main/specs/CTR-001-relay-timer.md) explains the alternative and the clock assumptions.

## Check the RISC-V build

Install the host tools and bare-metal target with rustup. The script runs formatting, lints, tests, a release build and the trace.

```sh
rustup toolchain install stable --profile minimal --component rustfmt,clippy --target riscv32imc-unknown-none-elf
sh ./scripts/check.sh
```

The release artifact is a `no_std` library for the ESP32-C3 instruction set. Running the example on a host does not establish GPIO timing, board behavior or formal correctness.

## Work across repositories

- [Kovka Research](https://github.com/bimawa/Kovka-Research) holds the design notes, draft specifications and research log.
- [KnowledgeQuery](https://github.com/bimawa/KnowledgeQuery) manages requirements and links to source code. The reference model builds independently.
- [Development guide](AGENTS.md) lists checks and the boundary between the draft contract and its implementation.

The next experiment is to find a trace on which two plausible interpretations of one requirement give different outputs.
