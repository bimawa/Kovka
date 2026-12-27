mod human;
pub(super) mod judge;
mod machine;
#[cfg(test)]
mod tests;

use super::pipeline::{samples, shortest, ORIGINS};
use super::search::explore;
use kovka_ir::{
    Action::{Clear, Keep, SaveNow},
    Event::{Reset, Start, Tick},
    Mode::{Active, Idle},
    Program, Rule, Span,
};
use kovka_relay_model::anvil::{
    check,
    Contract::{Draft, Weak},
};
use kovka_relay_model::smith;
use kovka_relay_timer::Event;
use machine::Record;

const RESTART: &str = include_str!("peers/restart.txt");
const PULSE: Span = Span(5_000);

fn restart_records() -> [Record; 6] {
    [
        (11, Idle, Tick, Clear),
        (12, Idle, Start, SaveNow),
        (13, Idle, Reset, Clear),
        (21, Active, Tick, Keep),
        (22, Active, Start, SaveNow),
        (23, Active, Reset, Clear),
    ]
    .map(|(id, mode, event, action)| Record {
        id,
        rule: Rule {
            mode,
            event,
            action,
        },
    })
}

fn compare_table(expected: &Program, source: &str) -> [Program; 2] {
    let mut text = source.to_owned();
    let mut records = restart_records();
    let edits = expected.rules();
    for rule in edits.iter().rev() {
        human::set_action(&mut text, rule.mode, rule.event, rule.action).unwrap();
    }
    for rule in edits {
        machine::set_action(PULSE, &mut records, rule.mode, rule.event, rule.action).unwrap();
    }

    let human = human::submit(&text).unwrap();
    let machine = machine::submit(PULSE, &records).unwrap();
    assert_eq!(&human, expected, "Human: {text}");
    assert_eq!(&machine, expected, "Machine: {records:?}");

    let mut lines = text.lines();
    let mut reordered = String::with_capacity(text.len());
    reordered.push_str(lines.next().unwrap());
    for line in lines.rev() {
        reordered.push('\n');
        reordered.push_str(line);
    }
    records.reverse();
    assert_eq!(human::submit(&reordered), Ok(human));
    assert_eq!(machine::submit(PULSE, &records), Ok(machine));
    [human, machine]
}

fn corpus() {
    let mut tables = 0;
    let mut admitted = [0; 2];
    let mut traces = 0;
    for expected in smith::candidates() {
        let pair = compare_table(&expected, RESTART);
        tables += 1;
        for (count, contract) in admitted.iter_mut().zip([Draft, Weak]) {
            let verdict = check(contract, &pair[0]);
            assert_eq!(verdict, check(contract, &pair[1]), "{expected:?}");
            *count += usize::from(verdict.is_ok());
        }
        for origin in ORIGINS {
            let (visited, _) = explore(|trace| {
                for (now, _, [human, machine]) in samples(&pair, origin, trace) {
                    assert_eq!(human, machine, "{expected:?} at {now:#x} on {trace:?}");
                }
                false
            });
            assert_eq!(visited, 1_029);
            traces += visited;
        }
    }
    assert_eq!((tables, admitted), (216, [1, 2]));
    println!("P1 Human/Machine: {tables} tables, both row orders; D/W admissions {admitted:?}.");
    println!("All {traces} paired replays agree at every observation, including rollover.");
}

fn controls() {
    let mut text = RESTART.to_owned();
    let mut records = restart_records();
    let submit = |text: &str, records: &[Record]| {
        let program = human::submit(text).unwrap();
        assert_eq!(machine::submit(PULSE, records), Ok(program));
        program
    };
    let restart = submit(&text, &records);
    assert!(check(Draft, &restart).is_err());
    human::set_action(&mut text, Active, Start, Keep).unwrap();
    machine::set_action(PULSE, &mut records, Active, Start, Keep).unwrap();
    let ignore = submit(&text, &records);
    assert!(check(Draft, &ignore).is_ok());
    let choices = [ignore, restart];
    for program in &choices {
        assert!(check(Weak, program).is_ok());
    }
    let witness = shortest(&choices);
    assert_eq!(
        witness,
        [(0, Event::Start), (1, Event::Start), (5_000, Event::Tick)]
    );
    let expiry = [
        (0, Event::Start),
        (5_000, Event::Start),
        (9_999, Event::Tick),
        (10_000, Event::Tick),
    ];
    for origin in ORIGINS {
        let levels = |trace| {
            samples(&choices, origin, trace).map(|(_, _, states)| states.map(|s| s.is_on()))
        };
        assert!(levels(&witness).eq([[true; 2], [true; 2], [false, true]]));
        assert!(levels(&expiry).eq([[true; 2], [true; 2], [true; 2], [false; 2]]));
    }
    println!("D repair: Active.Start changed from SaveNow to Keep in both inputs.");
    println!("W needs clarification: {witness:?} ends OFF for Ignore, ON for Restart.");

    human::set_action(&mut text, Active, Reset, Keep).unwrap();
    machine::set_action(PULSE, &mut records, Active, Reset, Keep).unwrap();
    let broken = submit(&text, &records);
    assert!(check(Draft, &broken).is_err() && check(Weak, &broken).is_err());
    assert_eq!(
        shortest(&[ignore, broken]),
        [(0, Event::Start), (0, Event::Reset)]
    );
}

pub(super) fn run() {
    corpus();
    controls();
    judge::run();
}
