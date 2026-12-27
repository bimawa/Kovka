use super::super::{Accepted, Answer, Candidate, Contract, Replay, PULSE};
use kovka_ir::{
    Action,
    Event::{self, Reset, Start, Tick},
    Program, Stamp, State,
};

const CASES: &[&[(u32, Event)]] = &[
    &[
        (41, Start),
        (509, Start),
        (5_040, Tick),
        (5_041, Tick),
        (5_508, Tick),
        (5_509, Tick),
    ],
    &[
        (73, Start),
        (5_071, Start),
        (5_074, Tick),
        (5_075, Reset),
        (5_075, Start),
        (10_075, Tick),
    ],
    &[
        (229, Start),
        (5_229, Start),
        (10_228, Tick),
        (10_229, Tick),
        (10_231, Start),
        (10_231, Reset),
    ],
    &[
        (83, Reset),
        (211, Tick),
        (283, Start),
        (501, Start),
        (901, Start),
        (5_501, Tick),
        (5_901, Tick),
    ],
    &[
        (331, Start),
        (u32::MAX - 91, Tick),
        (u32::MAX - 90, Start),
        (u32::MAX, Reset),
    ],
];

pub(super) fn rust_step(
    slots: &[Action; 6],
    state: Option<u32>,
    now: u32,
    event: Event,
) -> Option<u32> {
    let live = state.filter(|&saved| now.wrapping_sub(saved) < PULSE.0);
    let rhs = |action| match action {
        Action::Clear => None,
        Action::Keep => live,
        Action::SaveNow => Some(now),
    };
    match (live, event) {
        (None, Tick) => rhs(slots[0]),
        (None, Start) => rhs(slots[1]),
        (None, Reset) => rhs(slots[2]),
        (Some(_), Tick) => rhs(slots[3]),
        (Some(_), Start) => rhs(slots[4]),
        (Some(_), Reset) => rhs(slots[5]),
    }
}

fn check(program: &Program, candidate: &Candidate, contract: Contract) -> bool {
    for origin in [0x3517_01a3_u32, u32::MAX - 417] {
        for &trace in CASES {
            let mut replay = Replay::new(program, contract);
            let mut saved = None;
            for &(elapsed, event) in trace {
                if replay.sample(origin, elapsed, event).is_none() {
                    return false;
                }
                if let Candidate::Rust(slots) = candidate {
                    saved = rust_step(slots, saved, origin.wrapping_add(elapsed), event);
                    if saved.map(Stamp).map_or(State::Idle, State::Active) != replay.state {
                        return false;
                    }
                }
            }
        }
    }
    true
}

pub(super) fn agrees(accepted: &Accepted, answer: &Answer) -> bool {
    match (accepted, answer) {
        (Accepted::Repair(program), Answer::Ready(candidate)) => {
            check(program, candidate, Contract::Draft)
        }
        (Accepted::Clarification(pair), Answer::Clarify(candidates, _)) => pair
            .iter()
            .zip(candidates)
            .all(|(program, candidate)| check(program, candidate, Contract::Weak)),
        _ => unreachable!("only the reviewed answer can be scored"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Assignment, Route, Task};
    use super::*;

    #[test]
    fn private_replay_checks_the_contract_and_the_compiled_saved_stamp() {
        let a = Assignment::new(Task::RepairStart, Route::Rust);
        let ignore = a.ignore();
        let restart = a.base.submit().unwrap();
        assert!(!check(&restart, &a.base, Contract::Draft));
        assert!(check(&restart, &a.base, Contract::Weak));
        assert!(!check(&restart, &ignore, Contract::Weak));
        let faulty = Assignment::new(Task::RepairReset, Route::Machine).base;
        assert!(!check(&faulty.submit().unwrap(), &faulty, Contract::Draft));
    }
}
