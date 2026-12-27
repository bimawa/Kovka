#![forbid(unsafe_code)]

use super::search::explore;
use kovka_ir::{Action, Event as Input, Mode, Program, Stamp, State};
use kovka_relay_generated as forge;
use kovka_relay_model::anvil::Contract::{Draft, Weak};
use kovka_relay_model::{admitted, anvil::check, smith};
use kovka_relay_timer::Event::{self, Reset, Start, Tick};
use kovka_relay_timer::RelayTimer;

pub(super) const ORIGINS: [u32; 2] = [0, 0xffff_fff0];
const TRANSITIONS: usize = 15_006;

fn draft_admissions(ignore: &Program) -> (usize, usize) {
    let mut total = 0;
    let mut accepted = 0;
    for candidate in smith::candidates() {
        total += 1;
        if let Ok(count) = check(Draft, &candidate) {
            assert_eq!(count, TRANSITIONS);
            assert_eq!(&candidate, ignore, "D admitted a non-Ignore program");
            accepted += 1;
        }
    }
    (total, accepted)
}

fn bad_reset(ignore: &Program) -> Program {
    let mut rules = ignore.rules();
    for rule in &mut rules {
        if rule.mode == Mode::Active && rule.event == Input::Reset {
            rule.action = Action::Keep;
        }
    }
    Program::from_rules(ignore.pulse(), &rules).expect("changing an action preserves the keys")
}

pub(super) fn samples<'a>(
    pair: &'a [Program; 2],
    origin: u32,
    trace: &'a [(u32, Event)],
) -> impl Iterator<Item = (u32, Event, [State; 2])> + 'a {
    let mut states = [State::Idle; 2];
    trace.iter().map(move |&(elapsed, event)| {
        let now = origin.wrapping_add(elapsed);
        let input = match event {
            Tick => Input::Tick,
            Start => Input::Start,
            Reset => Input::Reset,
        };
        for (state, program) in states.iter_mut().zip(pair) {
            *state = program.step(*state, Stamp(now), input);
        }
        (now, event, states)
    })
}

pub(super) fn shortest(pair: &[Program; 2]) -> Vec<(u32, Event)> {
    let (_, witness) =
        explore(|trace| samples(pair, 0, trace).any(|(_, _, [a, b])| a.is_on() != b.is_on()));
    witness.expect("expected a visible mismatch within bounds")
}

fn show(label: &str, pair: &[Program; 2]) {
    let trace = shortest(pair);
    println!("{label}: shortest visible mismatch within bounds, origin 0 ms");
    let level = |state: State| if state.is_on() { "ON" } else { "OFF" };
    for (now, event, [a, b]) in samples(pair, 0, &trace) {
        let note = if a.is_on() != b.is_on() {
            "  <- first output difference"
        } else if a != b {
            "  (different saved times, not a witness)"
        } else {
            ""
        };
        println!("  {event:?} at {now} ms: {} / {}{note}", level(a), level(b));
    }
}

fn checked_starts<'a>(
    pair: &'a [Program; 2],
    origin: u32,
    trace: &'a [(u32, Event)],
) -> impl Iterator<Item = [Option<u32>; 2]> + 'a {
    let mut reference = RelayTimer::default();
    let (mut ignore, mut restart) = (None, None);
    samples(pair, origin, trace).map(move |(now, event, states)| {
        let input = match event {
            Tick => forge::Event::Tick,
            Start => forge::Event::Start,
            Reset => forge::Event::Reset,
        };
        let outputs = [
            forge::ignore(&mut ignore, now, input),
            forge::restart(&mut restart, now, input),
        ];
        let saved = states.map(|state| match state {
            State::Idle => None,
            State::Active(Stamp(start)) => Some(start),
        });
        assert_eq!(
            (outputs, [ignore, restart]),
            (states.map(State::is_on), saved),
            "Forge vs IR at {now:#010x} on {trace:?}"
        );
        assert_eq!(
            outputs[0],
            reference.observe(now, event),
            "Ignore vs reference at {now:#010x} on {trace:?}"
        );
        [ignore, restart]
    })
}

fn compare_all(pair: &[Program; 2], origin: u32) -> (usize, usize) {
    let mut samples = 0;
    let (traces, _) = explore(|trace| {
        samples += checked_starts(pair, origin, trace).count();
        false
    });
    (traces, samples)
}

pub(super) fn run() {
    let pair = admitted();
    let (total, draft) = draft_admissions(&pair[0]);
    assert_eq!((total, draft), (216, 1));
    for program in &pair {
        assert_eq!(check(Weak, program), Ok(TRANSITIONS));
    }
    let bad = bad_reset(&pair[0]);
    assert!(check(Draft, &bad).is_err());
    assert!(check(Weak, &bad).is_err());

    println!("\nSmith: {total} candidates. Anvil: exhaustive finite transition checks.");
    println!("Each acceptance covers {TRANSITIONS} transitions: idle or age 0..=5000 ms");
    println!("(saturated at expiry) times three events.");
    println!("D (CTR-001 draft r1) admits {draft}: Ignore. D rejects Restart.");
    println!(
        "W (EXP-001 research r1) admits {}: Ignore and Restart.",
        pair.len()
    );
    println!("Both reject bad Reset (Active.Reset keeps the pulse).");
    show("D expected / bad Reset actual", &[pair[0], bad]);
    show("W pair: Ignore / Restart", &pair);

    println!("Bounded host checks: Forge vs IR outputs and saved times for both policies;");
    println!("Ignore output also compared with the unchanged reference.");
    for origin in ORIGINS {
        let (traces, samples) = compare_all(&pair, origin);
        assert_eq!((traces, samples), (1_029, 3_027));
        println!("  {origin:#010x}: all prefixes of {traces} traces ({samples} samples) agree.");
    }
    println!("No proof of equivalence or hardware timing claim.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ignore_satisfies_the_draft() {
        let [ignore, restart] = admitted();
        assert_eq!(draft_admissions(&ignore), (216, 1));
        assert!(check(Draft, &restart).is_err());
    }

    #[test]
    fn both_contracts_reject_reset_that_keeps_the_output_on() {
        let [ignore, _] = admitted();
        let bad = bad_reset(&ignore);
        assert!(check(Draft, &bad).is_err());
        assert!(check(Weak, &bad).is_err());
        let pair = [ignore, bad];
        let trace = shortest(&pair);
        assert_eq!(trace, [(0, Start), (0, Reset)]);
        let levels = samples(&pair, 0, &trace).map(|(_, _, states)| states.map(State::is_on));
        assert!(levels.eq([[true, true], [false, true]]));
    }

    #[test]
    fn weak_pair_differs_visibly_only_at_the_original_expiry() {
        let pair = admitted();
        for program in &pair {
            assert_eq!(check(Weak, program), Ok(15_006));
        }
        let trace = shortest(&pair);
        assert_eq!(trace, [(0, Start), (1, Start), (5_000, Tick)]);
        let starts = [[Some(0); 2], [Some(0), Some(1)], [None, Some(1)]];
        assert!(checked_starts(&pair, 0, &trace).eq(starts));
    }

    #[test]
    fn forge_and_reference_agree_with_ir_at_every_bounded_prefix() {
        let pair = admitted();
        for origin in ORIGINS {
            assert_eq!(compare_all(&pair, origin), (1_029, 3_027));
        }
    }

    #[test]
    fn start_at_expiry_after_rollover_begins_a_full_new_pulse() {
        let trace = [(0, Start), (5_000, Start), (9_999, Tick), (10_000, Tick)];
        let starts = [
            [Some(0xffff_fff0); 2],
            [Some(0x1378); 2],
            [Some(0x1378); 2],
            [None; 2],
        ];
        assert!(checked_starts(&admitted(), 0xffff_fff0, &trace).eq(starts));
    }

    #[test]
    fn last_observable_millisecond_before_a_full_cycle_expires_the_pulse() {
        let trace = [(0, Start), (u32::MAX, Tick)];
        assert!(checked_starts(&admitted(), 1, &trace).eq([[Some(1); 2], [None; 2]]));
    }
}
