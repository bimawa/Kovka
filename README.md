# Kovka

Kovka is a systems programming experiment. Can an engineer and an agent edit the same behavior independently, then use a short example to decide whether it meets the contract?

**Status:** this Rust workspace checks and generates code for one small relay timer. It is not a general compiler or verifier.

[Human](experiments/relay-timer/examples/hammer/peers/human.rs) reads [editable relay text](experiments/relay-timer/examples/hammer/peers/restart.txt). [Machine](experiments/relay-timer/examples/hammer/peers/machine.rs) accepts typed records without a text round trip. Both submit to [`Program::from_rules`](crates/kovka-ir/src/lib.rs), which requires a nonzero pulse and one rule for each of six mode/event pairs. The notation is experimental, not a language grammar or a wire format.

## Run the relay experiment

From the workspace root with stable Rust installed through rustup:

```sh
cargo +stable test --workspace --locked
cargo +stable run --locked --example trace
cargo +stable run --locked --example hammer
```

[Trace](experiments/relay-timer/examples/trace.rs) starts a five-second pulse at `0xfffffff0` on a wrapping 32-bit millisecond clock. The [reference model](experiments/relay-timer/src/lib.rs) compares elapsed time, not raw timestamps. It expires the pulse first, applies the event, then samples the command. A START exactly at expiry begins a new pulse with no OFF sample.

[Hammer](experiments/relay-timer/examples/hammer/pipeline.rs) shows the difference between an open question and a defect. Times below are elapsed milliseconds from boot, initially idle.

- **Choice:** `Start 0, Start 1, Tick 5000` ends **OFF** for Ignore and **ON** for Restart. At 1 ms only the saved times differ. [CTR-001 draft revision 1](https://github.com/bimawa/Kovka-Research/blob/main/specs/CTR-001-relay-timer.md) (**D**) requires Ignore. [EXP-001 experimental revision 1](https://github.com/bimawa/Kovka-Research/blob/main/specs/EXP-001-relay-choice.md) (**W**) permits keeping or replacing the saved time on each still-active START. W does not change D. Only a human reviewer can approve a new revision.
- **Defect:** change Ignore's `Active.Reset` from `Clear` to `Keep`. The table is structurally valid, but both contracts reject it. `Start 0, Reset 0` gives **OFF expected, ON actual**.

## Compare the inputs

The [P1 harness](experiments/relay-timer/examples/hammer/peers.rs) runs inside Hammer. It edits the two Restart fixtures in opposite orders, checks all 216 tables against Smith's expected IR, reverses the rows and resubmits. It compares both contract verdicts and replays the resulting pair from both clock origins. To repair Restart under D, change `on Active Start => save_now;` to `on Active Start => keep;` or set that record's action to `Keep`. Do not change the contract.

Errors follow `ZeroPulse`, then duplicates in `KEYS` order, then missing keys in `KEYS` order. For a duplicate, Human identifies the second row by a half-open byte range. Machine returns both the record ID and its zero-based index in the submitted array; IDs may repeat. [Diagnostic cases](experiments/relay-timer/examples/hammer/peers/tests.rs) also cover missing rows and failed edits.

## Dry-run a paired judge

`cargo +stable run --locked --example hammer` also scores [scripted attempts](experiments/relay-timer/examples/hammer/peers/judge/scripts.rs), not models. On each input, **D** asks for a repair or an unchanged clean program. **W** asks for clarification: submit two valid alternatives and an ordered trace whose sampled commands differ at least once. A single valid program is not an answer to W. The [judge](experiments/relay-timer/examples/hammer/peers/judge.rs) checks the whole trace, including samples after a difference.

Only action replacements are in scope. In particular, idle `Keep` is outside the 216 tables even when Anvil accepts it. The judge checks the issued base and contract, submits through the assigned adapter, runs Anvil and scores admitted programs against held-out unwrapped-time expectations. The scripts cannot use a private result to choose another attempt. First and final rates include invalid submissions, timeouts and unknowns.

The host example carries [byte-pinned copies](experiments/relay-timer/examples/hammer/peers/judge/contracts) of both research contracts. Do not update a snapshot to make a repair pass. SHA-256 is a development dependency only; cache the locked crates before running without network access. No sibling checkout, credentials, model or board is needed.

## Score decoded attempts with `--trial` (v1)

Hammer is a [trusted local scorer](experiments/relay-timer/examples/hammer/peers/judge/trial.rs), not a model runner. The caller decodes responses and manages retries. Send one whitespace-separated ASCII request per stdin line:

```text
ROUTE TASK READY TABLE
ROUTE TASK ASK TABLE TABLE t:E:xy [t:E:xy ...]
```

- `ROUTE`: `rust`, `human` or `machine`. `TASK`: `start` or `reset` (D repair), `clean` (D unchanged) or `weak` (W clarification).
- `TABLE`: six uppercase actions in `KEYS` order: Idle then Active, each Tick, Start, Reset. `C` clears, `K` keeps (Active only), `S` saves now.
- `t`: nondecreasing decimal elapsed milliseconds, `0` to `4294967295`. `E`: `T`, `S` or `R`. `xy`: sampled bits (`1` means ON) for the two tables in order.

```sh
cargo +stable run --release --locked --example hammer -- --trial <<'EOF'
rust start READY CSCKSC
human weak ASK CSCKKC CSCKSC 0:S:11 1:S:11 5000:T:01
EOF
```

Hammer flushes one verdict per row: `BEHAVIOR` then `PASS` here. Restart violates D but supplies a valid alternative under W. Other verdicts are `SYNTAX`, `SCOPE`, `STRUCTURE`, `GUESS`, `WITNESS`, `STALE` and `PRIVATE`.

The Rust baseline selects only `None`, `live` or `Some(now)` in six precompiled `match (live, event)` arms after expiry. Hammer never compiles submitted text. `PASS` requires public review and both the original and [additional trial checks](experiments/relay-timer/examples/hammer/peers/judge/trial/private.rs) against unwrapped time, including rollover. Rust's saved state must also match the IR. `PRIVATE` means public review passed but a private check failed. Keep private results out of repair feedback.

## What the checks establish

- **Candidate set.** Smith enumerates `2³ × 3³ = 216` representative tables for a 5,000 ms pulse. Idle `Keep` behaves like `Clear`. Within this set, D admits only Ignore; W admits Ignore and Restart.
- **Finite model.** [Anvil](experiments/relay-model/src/anvil.rs) checks duration and successor ages independently of the interpreter. Each admission covers all **15,006 abstract transitions**: idle or ages 0 through 5,000 ms (capped at expiry), times three events.
- **Generated code.** [Forge](experiments/relay-generated/forge.rs) lowers the two W-admitted programs at [build time](experiments/relay-generated/build.rs) to standalone `no_std` Rust in `OUT_DIR/relay.rs`. Neither compilation nor execution needs an LLM or [KnowledgeQuery](https://github.com/bimawa/KnowledgeQuery).
- **Bounded host tests.** Hammer compares both compiled functions' outputs and saved times with the interpreter, plus Ignore's output with the reference. They agree on **1,029 traces per clock origin** (`0` and `0xfffffff0`). The [search](experiments/relay-timer/examples/hammer/search.rs) tries one to three events, shortest first, starting at elapsed zero. Later gaps are 0, 1, 4,000, 4,999, 5,000 or 5,001 ms; event order is Tick, Start, Reset. Neither this agreement nor the finite check proves the generated code correct.

## Check the bare-metal build

```sh
rustup toolchain install stable --profile minimal --component rustfmt,clippy --target riscv32imc-unknown-none-elf
sh ./scripts/check.sh
```

The [script](scripts/check.sh) checks formatting, runs strict Clippy, host tests and both examples, and cross-compiles the workspace's release libraries, including the generated relay, for RV32IMC. The examples simulate time on the host. No board runs or GPIO timing measurements are involved.

[Development guide](AGENTS.md) · [P0 results](https://github.com/bimawa/Kovka-Research/blob/main/research/009-semantic-pipeline.md) · [Input parity](https://github.com/bimawa/Kovka-Research/blob/main/research/010-peer-inputs.md) · [Offline judge](https://github.com/bimawa/Kovka-Research/blob/main/research/011-offline-judge.md) · [Research roadmap](https://github.com/bimawa/Kovka-Research/blob/main/docs/roadmap.md)
