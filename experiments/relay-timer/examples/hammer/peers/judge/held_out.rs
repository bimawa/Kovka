use super::{Contract, Replay};
use kovka_ir::{
    Event::{self, Reset, Start, Tick},
    Program,
};

const TRACES: &[&[(u32, Event)]] = &[
    &[(0, Start), (17, Start), (5_000, Tick), (5_017, Tick)],
    &[(0, Start), (4_999, Start), (5_000, Tick), (9_999, Tick)],
    &[(37, Start), (5_037, Start), (10_036, Tick), (10_037, Tick)],
    &[(197, Tick), (241, Start), (241, Reset)],
    &[(691, Reset), (691, Start), (u32::MAX, Tick)],
];

pub(super) fn agrees(program: &Program, contract: Contract) -> bool {
    [1_381, u32::MAX - 13].into_iter().all(|origin| {
        TRACES.iter().all(|trace| {
            let mut replay = Replay::new(program, contract);
            trace
                .iter()
                .all(|&(elapsed, event)| replay.sample(origin, elapsed, event).is_some())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::super::{machine, restart_records, PULSE};
    use super::{agrees, Contract::*, Event};
    use kovka_ir::{Action::Keep, Mode::Active};

    #[test]
    fn only_weak_accepts_restart() {
        let restart = machine::submit(PULSE, &restart_records()).unwrap();
        assert!(!agrees(&restart, Draft));
        assert!(agrees(&restart, Weak));
    }

    #[test]
    fn both_contracts_detect_a_reset_that_leaves_the_relay_on() {
        let mut records = restart_records();
        machine::set_action(PULSE, &mut records, Active, Event::Start, Keep).unwrap();
        let ignore = machine::submit(PULSE, &records).unwrap();
        machine::set_action(PULSE, &mut records, Active, Event::Reset, Keep).unwrap();
        let broken = machine::submit(PULSE, &records).unwrap();
        for contract in [Draft, Weak] {
            assert!(agrees(&ignore, contract));
            assert!(!agrees(&broken, contract));
        }
    }
}
