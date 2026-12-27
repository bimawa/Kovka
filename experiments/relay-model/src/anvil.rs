use core::iter::once;
use kovka_ir::{Action, Event, Mode, Program, Span};

const PULSE_MS: u32 = 5_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Contract {
    Draft,
    Weak,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Violation {
    Duration {
        expected: Span,
        observed: Span,
    },
    Transition {
        age: Option<u32>,
        event: Event,
        observed: Option<u32>,
    },
}

pub fn check(contract: Contract, p: &Program) -> Result<usize, Violation> {
    let pulse = p.pulse();
    if pulse != Span(PULSE_MS) {
        return Err(Violation::Duration {
            expected: Span(PULSE_MS),
            observed: pulse,
        });
    }

    let mut checked = 0;
    for age in once(None).chain((0..=PULSE_MS).map(Some)) {
        for event in [Event::Tick, Event::Start, Event::Reset] {
            let observed = next_age(p, age, event);
            if !permits(contract, age, event, observed) {
                return Err(Violation::Transition {
                    age,
                    event,
                    observed,
                });
            }
            checked += 1;
        }
    }
    Ok(checked)
}

fn next_age(p: &Program, age: Option<u32>, event: Event) -> Option<u32> {
    let live = age.filter(|&ms| ms < p.pulse().0);
    let mode = if live.is_some() {
        Mode::Active
    } else {
        Mode::Idle
    };
    match p.action(mode, event) {
        Action::Clear => None,
        Action::Keep => live,
        Action::SaveNow => Some(0),
    }
}

fn permits(contract: Contract, age: Option<u32>, event: Event, observed: Option<u32>) -> bool {
    match (event, age) {
        (Event::Reset, _) | (Event::Tick, None | Some(PULSE_MS..)) => observed.is_none(),
        (Event::Start, None | Some(PULSE_MS..)) => observed == Some(0),
        (Event::Start, Some(_)) if contract == Contract::Weak => {
            observed == age || observed == Some(0)
        }
        (Event::Start | Event::Tick, Some(_)) => observed == age,
    }
}

#[cfg(test)]
mod tests {
    use super::Contract::{Draft, Weak};
    use super::*;
    use kovka_ir::Action::{Clear, Keep, SaveNow};
    use kovka_ir::Event::{Reset, Start, Tick};
    use kovka_ir::Mode::{Active, Idle};
    use kovka_ir::Rule;

    fn candidate(pulse: u32, tick: Action, start: Action, reset: Action) -> Program {
        let rules = [
            (Idle, Tick, Keep),
            (Idle, Start, SaveNow),
            (Idle, Reset, Clear),
            (Active, Tick, tick),
            (Active, Start, start),
            (Active, Reset, reset),
        ]
        .map(|(mode, event, action)| Rule {
            mode,
            event,
            action,
        });
        Program::from_rules(Span(pulse), &rules).unwrap()
    }

    #[test]
    fn only_weak_allows_restarting_an_active_pulse() {
        let ignore = candidate(5_000, Keep, Keep, Clear);
        let restart = candidate(5_000, Keep, SaveNow, Clear);
        assert_eq!(check(Draft, &ignore), Ok(15_006));
        assert_eq!(check(Weak, &ignore), Ok(15_006));
        assert_eq!(check(Weak, &restart), Ok(15_006));
        assert_eq!(
            check(Draft, &restart),
            Err(Violation::Transition {
                age: Some(1),
                event: Start,
                observed: Some(0),
            })
        );
    }

    #[test]
    fn wrong_duration_is_rejected_before_transitions() {
        let faulty = candidate(4_999, Clear, Keep, Clear);
        for contract in [Draft, Weak] {
            assert_eq!(
                check(contract, &faulty),
                Err(Violation::Duration {
                    expected: Span(5_000),
                    observed: Span(4_999),
                })
            );
        }
    }

    #[test]
    fn both_contracts_reject_wrong_active_transitions() {
        for (program, age, event, observed) in [
            (candidate(5_000, Keep, Keep, Keep), 0, Reset, Some(0)),
            (candidate(5_000, Keep, Clear, Clear), 0, Start, None),
            (candidate(5_000, SaveNow, Keep, Clear), 1, Tick, Some(0)),
        ] {
            for contract in [Draft, Weak] {
                assert_eq!(
                    check(contract, &program),
                    Err(Violation::Transition {
                        age: Some(age),
                        event,
                        observed,
                    })
                );
            }
        }
    }

    #[test]
    fn expiry_selects_the_idle_row_before_the_event() {
        let ignore = candidate(5_000, Keep, Keep, Clear);
        assert_eq!(next_age(&ignore, Some(4_999), Start), Some(4_999));
        assert_eq!(next_age(&ignore, Some(4_999), Tick), Some(4_999));
        assert_eq!(next_age(&ignore, Some(5_000), Start), Some(0));
        assert_eq!(next_age(&ignore, Some(5_000), Tick), None);
    }
}
