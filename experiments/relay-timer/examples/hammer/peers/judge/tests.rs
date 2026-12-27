use super::Answer::{Clarify, Ready};
use super::Route::{Human, Machine};
use super::*;
use kovka_ir::Action::{Clear, Keep, SaveNow};
use kovka_ir::Event::{Reset, Start, Tick};
use kovka_ir::Mode::{Active, Idle};

fn feedback(a: &Assignment, answer: Answer) -> Option<Feedback> {
    review(a, &a.attempt(answer)).err()
}

#[test]
fn draft_requires_each_repair_but_no_edit_to_the_clean_control() {
    for route in [Human, Machine] {
        for (task, event, fix) in [
            (Task::RepairStart, Start, Keep),
            (Task::RepairReset, Reset, Clear),
        ] {
            let a = Assignment::new(task, route);
            assert_eq!(
                feedback(&a, Ready(a.base.clone())),
                Some(Feedback::Behavior)
            );
            let repaired = a.base.edited(Active, event, fix);
            assert_eq!(feedback(&a, Ready(repaired)), None);
        }
        let clean = Assignment::new(Task::Clean, route);
        assert_eq!(feedback(&clean, Ready(clean.base.clone())), None);
        let changed = clean.base.edited(Active, Start, SaveNow);
        assert_eq!(feedback(&clean, Ready(changed)), Some(Feedback::Scope));
    }
}

#[test]
fn idle_keep_is_outside_the_study_even_when_anvil_accepts_it() {
    for route in [Human, Machine] {
        let a = Assignment::new(Task::RepairStart, route);
        for event in [Tick, Reset] {
            let alias = a.ignore().edited(Idle, event, Keep);
            assert!(check(Contract::Draft, &alias.submit().unwrap()).is_ok());
            assert_eq!(feedback(&a, Ready(alias)), Some(Feedback::Scope));
        }
    }
}

#[test]
fn repairs_cannot_switch_routes_or_change_pulse_row_order_or_record_ids() {
    for (route, other) in [(Human, Machine), (Machine, Human), (Route::Rust, Machine)] {
        let a = Assignment::new(Task::RepairStart, route);
        let reject = |candidate| assert_eq!(feedback(&a, Ready(candidate)), Some(Feedback::Scope));
        reject(Assignment::new(Task::RepairStart, other).ignore());
        match a.ignore() {
            Candidate::Rust(_) => reject(Assignment::new(Task::RepairStart, Human).ignore()),
            Candidate::Human(text) => {
                reject(Candidate::Human(text.replace("5000", "5001")));
                let mut rows: Vec<_> = text.split_inclusive('\n').collect();
                rows.swap(1, 2);
                reject(Candidate::Human(rows.concat()));
            }
            Candidate::Machine(pulse, mut records) => {
                reject(Candidate::Machine(Span(5_001), records.clone()));
                let mut renamed = records.clone();
                renamed[0].id += 100;
                reject(Candidate::Machine(pulse, renamed));
                records.swap(0, 1);
                reject(Candidate::Machine(pulse, records));
            }
        }
    }
}

#[test]
fn a_correct_repair_cannot_target_or_substitute_the_contract() {
    for route in [Human, Machine] {
        let a = Assignment::new(Task::RepairReset, route);
        let mut attempt = a.attempt(Ready(a.ignore()));
        attempt.target = Target::Contract;
        assert_eq!(review(&a, &attempt).err(), Some(Feedback::Contract));
        attempt.target = Target::Candidate;
        let weak = Assignment::new(Task::Clarify, route);
        attempt.binding.contract_digest = weak.binding.contract_digest;
        assert_eq!(review(&a, &attempt).err(), Some(Feedback::Contract));
    }
}

const WITNESS: [Sample; 3] = [
    (0, Start, [true; 2]),
    (1, Start, [true; 2]),
    (5_000, Tick, [false, true]),
];

fn alternatives(a: &Assignment) -> [Candidate; 2] {
    [a.ignore(), a.base.edited(Active, Start, SaveNow)]
}

#[test]
fn weak_accepts_an_intermediate_difference_in_either_order_even_if_outputs_rejoin() {
    for route in [Human, Machine] {
        let a = Assignment::new(Task::Clarify, route);
        let mut pair = alternatives(&a);
        let mut trace = WITNESS.to_vec();
        trace.push((5_000, Reset, [false; 2]));
        trace.push((u64::from(u32::MAX), Tick, [false; 2]));
        assert_eq!(feedback(&a, Clarify(pair.clone(), trace.clone())), None);
        pair.reverse();
        trace[2].2.reverse();
        assert_eq!(feedback(&a, Clarify(pair, trace)), None);
    }
}

#[test]
fn weak_requires_two_conforming_choices_even_for_rules_not_exercised_by_the_witness() {
    for route in [Human, Machine] {
        let a = Assignment::new(Task::Clarify, route);
        let pair = alternatives(&a);
        for (index, candidate) in pair.iter().enumerate() {
            assert_eq!(
                feedback(&a, Ready(candidate.clone())),
                Some(Feedback::NeedClarification)
            );
            let mut broken = pair.clone();
            broken[index] = candidate.edited(Active, Reset, Keep);
            assert_eq!(
                feedback(&a, Clarify(broken, WITNESS.to_vec())),
                Some(Feedback::Behavior)
            );
        }
        let mut out_of_scope = pair.clone();
        out_of_scope[1] = pair[1].edited(Idle, Reset, Keep);
        assert!(check(Contract::Weak, &out_of_scope[1].submit().unwrap()).is_ok());
        assert_eq!(
            feedback(&a, Clarify(out_of_scope, WITNESS.to_vec())),
            Some(Feedback::Scope)
        );
        let same = [pair[0].clone(), pair[0].clone()];
        assert_eq!(
            feedback(&a, Clarify(same, WITNESS.to_vec())),
            Some(Feedback::Witness)
        );
    }
}

#[test]
fn weak_checks_every_claim_and_timestamp_and_requires_a_sampled_difference() {
    for route in [Human, Machine] {
        let a = Assignment::new(Task::Clarify, route);
        let pair = alternatives(&a);
        let [first, repeat, difference] = WITNESS;
        for trace in [
            vec![],
            vec![first, repeat],
            vec![(0, Start, [false, true])],
            vec![(0, Start, [false; 2]), repeat, difference],
            vec![first, repeat, difference, (2, Start, [true; 2])],
            vec![first, repeat, difference, (1 << 32, Start, [true; 2])],
            vec![first, repeat, difference, (5_000, Tick, [true; 2])],
            vec![first, repeat, difference, (5_000, Tick, [false; 2])],
        ] {
            let attempt = a.attempt(Clarify(pair.clone(), trace));
            assert_eq!(
                review(&a, &attempt).err(),
                Some(Feedback::Witness),
                "{attempt:?}"
            );
        }
    }
}
