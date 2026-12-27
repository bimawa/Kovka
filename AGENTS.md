# Working in Kovka

Use English for source comments, documentation, commit messages and issue text. Read [the project brief](https://github.com/bimawa/Kovka-Research/blob/main/docs/handoff.md) and [CTR-001](https://github.com/bimawa/Kovka-Research/blob/main/specs/CTR-001-relay-timer.md) before changing the relay model. In a sibling checkout these files are under `../Kovka-Research/`.

- The Rust workspace contains experiments. Keep host-only examples separate from the portable `no_std` library.
- Treat the contract and its revision as inputs. Propose behavior changes in the research repository and explain their effects with a concrete trace. Never change a requirement simply to fix a failing check.
- Run `sh ./scripts/check.sh` with stable Rust and the RV32IMC target installed. If a target is missing, report which checks actually ran.
- Distinguish host tests, cross-compilation, hardware measurements and formal proofs in reports. State the scope of every claim.
- Keep the repository independently buildable. Avoid dependencies on a local KnowledgeQuery database or a particular checkout path.
