#![no_std]
#![forbid(unsafe_code)]

pub mod anvil;
pub mod smith;

use kovka_ir::{Action, Event, Mode, Program};

pub fn admitted() -> [Program; 2] {
    let mut ignore = None;
    let mut restart = None;
    for program in smith::candidates() {
        if anvil::check(anvil::Contract::Weak, &program).is_err() {
            continue;
        }
        match program.action(Mode::Active, Event::Start) {
            Action::Keep if ignore.is_none() => ignore = Some(program),
            Action::SaveNow if restart.is_none() => restart = Some(program),
            action => panic!("unexpected or duplicate Active.Start action: {action:?}"),
        }
    }
    [
        ignore.expect("weak contract admitted no ignore policy"),
        restart.expect("weak contract admitted no restart policy"),
    ]
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::anvil::{check, Contract};
    use super::{admitted, smith};
    use kovka_ir::{Action, Event, Mode, Span};
    use std::vec::Vec;

    #[test]
    fn smith_covers_each_canonical_table_once() {
        let programs: Vec<_> = smith::candidates().collect();
        assert_eq!(programs.len(), 216);
        for (index, program) in programs.iter().enumerate() {
            assert!(!programs[..index].contains(program));
            assert_eq!(program.pulse(), Span(5_000));
            for rule in program.rules() {
                if rule.mode == Mode::Idle {
                    assert_ne!(rule.action, Action::Keep);
                }
            }
        }
    }

    #[test]
    fn draft_admits_only_ignore_and_weak_also_admits_restart() {
        let [ignore, restart] = admitted();
        assert_eq!(ignore.action(Mode::Active, Event::Start), Action::Keep);
        assert_eq!(restart.action(Mode::Active, Event::Start), Action::SaveNow);

        let mut draft = 0;
        let mut weak = 0;
        for program in smith::candidates() {
            if let Ok(transitions) = check(Contract::Draft, &program) {
                assert_eq!(transitions, 15_006);
                assert_eq!(program, ignore);
                draft += 1;
            }
            if let Ok(transitions) = check(Contract::Weak, &program) {
                assert_eq!(transitions, 15_006);
                assert!(program == ignore || program == restart);
                weak += 1;
            }
        }
        assert_eq!((draft, weak), (1, 2));
    }
}
