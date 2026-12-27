#![forbid(unsafe_code)]

use kovka_ir::{
    Action::{Clear, Keep, SaveNow},
    Event::{Reset, Start, Tick},
    IrError, Mode, Program, Rule, Span, Stamp, State,
};

fn rules() -> [Rule; 6] {
    [
        (Mode::Idle, Tick, Keep),
        (Mode::Idle, Start, SaveNow),
        (Mode::Idle, Reset, Clear),
        (Mode::Active, Tick, Keep),
        (Mode::Active, Start, Keep),
        (Mode::Active, Reset, Clear),
    ]
    .map(|(mode, event, action)| Rule {
        mode,
        event,
        action,
    })
}

#[test]
fn shuffled_rules_round_trip_in_canonical_order() {
    let [a, b, c, d, e, f] = rules();
    let program = Program::from_rules(Span(7), &[d, b, f, c, a, e]).unwrap();
    assert_eq!(program.rules(), rules());
    assert_eq!(
        Program::from_rules(program.pulse(), &program.rules()),
        Ok(program)
    );
    for rule in rules() {
        assert_eq!(program.action(rule.mode, rule.event), rule.action);
    }
}

#[test]
fn rejects_identical_and_conflicting_duplicates_by_key() {
    let [a, b, c, d, e, f] = rules();
    assert_eq!(
        Program::from_rules(Span(7), &[a, b, c, d, e, f, b]),
        Err(IrError::Duplicate(Mode::Idle, Start))
    );
    let conflict = Rule { action: Clear, ..e };
    assert_eq!(
        Program::from_rules(Span(7), &[conflict, b, c, d, e, f]),
        Err(IrError::Duplicate(Mode::Active, Start))
    );
}

#[test]
fn duplicate_pairs_follow_key_order_not_input_order() {
    let rows = rules();
    for (i, &first) in rows.iter().enumerate() {
        for &second in &rows[i + 1..] {
            for pair in [[first, second], [second, first]] {
                let mut input = rows.to_vec();
                input.extend(pair);
                assert_eq!(
                    Program::from_rules(Span(7), &input),
                    Err(IrError::Duplicate(first.mode, first.event)),
                    "{pair:?}"
                );
            }
        }
    }
}

#[test]
fn zero_pulse_precedes_duplicates_and_duplicates_precede_missing_keys() {
    let [_, b, _, d, e, f] = rules();
    let conflict = Rule {
        action: SaveNow,
        ..e
    };
    let mixed = [f, d, f, b, conflict, e];
    assert_eq!(
        Program::from_rules(Span(0), &mixed),
        Err(IrError::ZeroPulse)
    );
    assert_eq!(
        Program::from_rules(Span(7), &mixed),
        Err(IrError::Duplicate(Mode::Active, Start))
    );
    assert_eq!(
        Program::from_rules(Span(7), &[f, d, b, e]),
        Err(IrError::Missing(Mode::Idle, Tick))
    );
    assert_eq!(
        Program::from_rules(Span(7), &[f; 257]),
        Err(IrError::Duplicate(Mode::Active, Reset))
    );
}

#[test]
fn rejects_missing_keys_and_zero_pulses() {
    let [a, b, c, d, _, f] = rules();
    assert_eq!(
        Program::from_rules(Span(7), &[a, b, c, d, f]),
        Err(IrError::Missing(Mode::Active, Start))
    );
    assert_eq!(
        Program::from_rules(Span(0), &rules()),
        Err(IrError::ZeroPulse)
    );
}

#[test]
fn executes_unusual_actions_without_imposing_a_policy() {
    let mut rows = rules();
    rows[2].action = SaveNow;
    rows[3].action = SaveNow;
    rows[4].action = Clear;
    let program = Program::from_rules(Span(7), &rows).unwrap();
    let started = program.step(State::Idle, Stamp(4), Reset);
    assert_eq!(started, State::Active(Stamp(4)));
    let refreshed = program.step(started, Stamp(5), Tick);
    assert_eq!(refreshed, State::Active(Stamp(5)));
    assert_eq!(program.step(refreshed, Stamp(6), Start), State::Idle);
}

#[test]
fn expires_before_dispatch_at_the_configured_wrapping_deadline() {
    let program = Program::from_rules(Span(7), &rules()).unwrap();
    let saved = Stamp(u32::MAX - 2);
    let started = program.step(State::Idle, saved, Start);
    assert_eq!(started, State::Active(saved));
    assert_eq!(program.step(started, Stamp(3), Start), started);
    let expired = program.step(started, Stamp(4), Tick);
    assert!(!expired.is_on());
    let fresh = program.step(started, Stamp(4), Start);
    assert_eq!(fresh, State::Active(Stamp(4)));
    assert!(fresh.is_on());
    assert_eq!(program.step(fresh, Stamp(12), Tick), State::Idle);
}
