use super::{Action, Candidate, Contract, Event, Feedback, Mode, Task};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

type Hash = [u8; 32];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Versions {
    ir: u8,
    notation: u8,
    operations: u8,
    transport: u8,
    diagnostics: u8,
    task: u8,
    judge: u8,
}

const SUPPORTED: Versions = Versions {
    ir: 1,
    notation: 1,
    operations: 1,
    transport: 1,
    diagnostics: 1,
    task: 1,
    judge: 1,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Spec {
    contract: Contract,
    id: &'static str,
    revision: u8,
    status: &'static str,
}

fn pin(bytes: &[u8], expected: Hash) -> Hash {
    let actual: Hash = Sha256::digest(bytes).into();
    assert_eq!(actual, expected, "relay contract snapshot changed");
    actual
}

static DRAFT: LazyLock<Hash> = LazyLock::new(|| {
    pin(
        include_bytes!("contracts/CTR-001.snapshot"),
        [
            0x76, 0xe1, 0x59, 0x07, 0x02, 0x08, 0xd7, 0xb6, 0xd8, 0xbf, 0x1d, 0x18, 0x1a, 0xc3,
            0x43, 0x58, 0xcf, 0xa5, 0x56, 0x64, 0xd2, 0xc9, 0x93, 0x6f, 0xb6, 0x99, 0xa8, 0x03,
            0x86, 0xe3, 0xa6, 0x2e,
        ],
    )
});

static WEAK: LazyLock<Hash> = LazyLock::new(|| {
    pin(
        include_bytes!("contracts/EXP-001.snapshot"),
        [
            0xde, 0xd3, 0x35, 0x48, 0x41, 0xd1, 0x74, 0x96, 0xbe, 0x21, 0x52, 0xe3, 0x42, 0x17,
            0x91, 0x26, 0x53, 0x08, 0xed, 0x05, 0x7c, 0x24, 0x4e, 0xd5, 0xfa, 0xba, 0x83, 0xfb,
            0x11, 0x88, 0x1e, 0x89,
        ],
    )
});

fn snapshot(contract: Contract) -> (Spec, Hash) {
    let (id, status, digest) = match contract {
        Contract::Draft => ("CTR-001", "draft", *DRAFT),
        Contract::Weak => ("EXP-001", "experimental", *WEAK),
    };
    let spec = Spec {
        contract,
        id,
        revision: 1,
        status,
    };
    (spec, digest)
}

const INPUTS: &[&[u8]] = &[
    include_bytes!("../../../../../relay-model/src/anvil.rs"),
    include_bytes!("../../../../../../crates/kovka-ir/src/lib.rs"),
    include_bytes!("../../../../src/lib.rs"),
    include_bytes!("../../model.rs"),
    include_bytes!("../../peers.rs"),
    include_bytes!("../human.rs"),
    include_bytes!("../machine.rs"),
    include_bytes!("../judge.rs"),
    include_bytes!("scripts.rs"),
    include_bytes!("held_out.rs"),
    include_bytes!("binding.rs"),
    include_bytes!("trial.rs"),
    include_bytes!("trial/private.rs"),
];

fn fingerprint(inputs: &[&[u8]]) -> Hash {
    let mut hash = Sha256::new();
    for bytes in inputs {
        hash.update(Sha256::digest(bytes));
    }
    hash.finalize().into()
}

static CHECKER: LazyLock<Hash> = LazyLock::new(|| fingerprint(INPUTS));

fn action_code(action: Action) -> u8 {
    match action {
        Action::Clear => b'C',
        Action::Keep => b'K',
        Action::SaveNow => b'S',
    }
}

fn base_digest(candidate: &Candidate) -> Hash {
    let mut hash = Sha256::new();
    match candidate {
        Candidate::Human(text) => {
            hash.update(b"H");
            hash.update(text.as_bytes());
        }
        Candidate::Rust(slots) => {
            hash.update(b"R");
            hash.update(super::PULSE.0.to_le_bytes());
            hash.update(slots.map(action_code));
        }
        Candidate::Machine(pulse, records) => {
            hash.update(b"M");
            hash.update(pulse.0.to_le_bytes());
            for record in records {
                hash.update(record.id.to_le_bytes());
                hash.update([
                    match record.rule.mode {
                        Mode::Idle => b'I',
                        Mode::Active => b'A',
                    },
                    match record.rule.event {
                        Event::Tick => b'T',
                        Event::Start => b'S',
                        Event::Reset => b'R',
                    },
                    action_code(record.rule.action),
                ]);
            }
        }
    }
    hash.finalize().into()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Binding {
    pub(super) task: Task,
    pub(super) base: Hash,
    pub(super) contract_digest: Hash,
    spec: Spec,
    versions: Versions,
    checker: Hash,
}

impl Binding {
    pub(super) fn freeze(task: Task, base: &Candidate) -> Self {
        let (spec, contract_digest) = snapshot(task.contract());
        Self {
            task,
            base: base_digest(base),
            contract_digest,
            spec,
            versions: SUPPORTED,
            checker: *CHECKER,
        }
    }

    pub(super) fn validate(&self, expected: &Self, current: &Candidate) -> Result<(), Feedback> {
        if self.versions != SUPPORTED || expected.versions != SUPPORTED {
            return Err(Feedback::Version);
        }
        let (spec, digest) = snapshot(expected.task.contract());
        if [self, expected]
            .iter()
            .any(|b| b.spec != spec || b.contract_digest != digest)
        {
            return Err(Feedback::Contract);
        }
        if self != expected || self.checker != *CHECKER || self.base != base_digest(current) {
            return Err(Feedback::Stale);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{restart_records, review, Answer, Assignment, Route, Span, PULSE, RESTART};
    use super::*;

    #[test]
    fn current_bytes_must_still_match_the_issued_base() {
        let human = Assignment::new(Task::RepairStart, Route::Human);
        let spaced = Candidate::Human(format!(" {RESTART}"));
        assert_eq!(human.base.submit(), spaced.submit());
        assert_eq!(
            human.binding.validate(&human.binding, &spaced),
            Err(Feedback::Stale)
        );

        let machine = Assignment::new(Task::RepairStart, Route::Machine);
        let issued = machine.binding;
        let stale = |base| assert_eq!(issued.validate(&issued, &base), Err(Feedback::Stale));
        stale(machine.ignore());
        stale(Candidate::Machine(Span(5_001), restart_records().to_vec()));
        let mut rows = restart_records();
        rows.swap(0, 1);
        stale(Candidate::Machine(PULSE, rows.to_vec()));
        let mut rows = restart_records();
        rows[0].id ^= 0x100;
        stale(Candidate::Machine(PULSE, rows.to_vec()));
    }

    #[test]
    fn same_revision_does_not_authorize_other_bytes_or_metadata() {
        let a = Assignment::new(Task::RepairStart, Route::Human);
        let mut changed = include_bytes!("contracts/CTR-001.snapshot").to_vec();
        changed.push(b'\n');
        let mut echo = a.binding;
        echo.contract_digest = Sha256::digest(changed).into();
        assert_eq!(echo.validate(&a.binding, &a.base), Err(Feedback::Contract));
        let weak = Assignment::new(Task::Clarify, Route::Human).binding;
        echo = a.binding;
        echo.spec.status = weak.spec.status;
        assert_eq!(echo.validate(&a.binding, &a.base), Err(Feedback::Contract));
        assert_eq!(weak.validate(&a.binding, &a.base), Err(Feedback::Contract));
    }

    #[test]
    fn unsupported_schemas_are_not_stale_edits() {
        let a = Assignment::new(Task::Clean, Route::Machine);
        let v = SUPPORTED;
        for versions in [
            Versions { ir: 0, ..v },
            Versions { notation: 0, ..v },
            Versions { operations: 0, ..v },
            Versions { transport: 0, ..v },
            Versions {
                diagnostics: 0,
                ..v
            },
            Versions { task: 0, ..v },
            Versions { judge: 0, ..v },
        ] {
            let echo = Binding {
                versions,
                ..a.binding
            };
            assert_eq!(echo.validate(&a.binding, &a.base), Err(Feedback::Version));
            assert_eq!(echo.validate(&echo, &a.base), Err(Feedback::Version));
        }
    }

    #[test]
    fn pre_validator_checker_id_cannot_authorize_a_repair() {
        let a = Assignment::new(Task::RepairStart, Route::Human);
        let old_inputs: Vec<_> = INPUTS
            .iter()
            .copied()
            .filter(|source| *source != include_bytes!("binding.rs"))
            .collect();
        let mut old = a.attempt(Answer::Ready(a.ignore()));
        old.binding.checker = fingerprint(&old_inputs);
        assert_eq!(review(&a, &old).err(), Some(Feedback::Stale));
        let stale = Assignment {
            binding: old.binding,
            ..a
        };
        assert_eq!(review(&stale, &old).err(), Some(Feedback::Stale));
    }

    #[test]
    fn edited_checker_inputs_invalidate_even_a_matching_echo() {
        let a = Assignment::new(Task::Clean, Route::Machine);
        for index in 0..INPUTS.len() {
            let mut inputs = INPUTS.to_vec();
            inputs[index] = &inputs[index][1..];
            let stale = Binding {
                checker: fingerprint(&inputs),
                ..a.binding
            };
            assert_eq!(stale.validate(&a.binding, &a.base), Err(Feedback::Stale));
            assert_eq!(stale.validate(&stale, &a.base), Err(Feedback::Stale));
        }
    }
}
