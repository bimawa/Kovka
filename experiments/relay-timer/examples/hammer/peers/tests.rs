use super::machine::{Location, Record};
use super::{human, machine, restart_records, PULSE, RESTART};
use kovka_ir::{Action::Keep, Event::Reset, Event::Start, IrError, Mode::Active, Span};
use std::ops::Range;

fn assert_error(
    text: &str,
    pulse: Span,
    records: &[Record],
    error: IrError,
    span: Range<usize>,
    location: Location,
) {
    assert_eq!(
        human::submit(text),
        Err(human::Error::Structural(error, span)),
        "{text}"
    );
    assert_eq!(
        machine::submit(pulse, records),
        Err((error, location)),
        "{records:?}"
    );
}

#[test]
fn equivalent_edits_preserve_verdicts_and_replay() {
    super::corpus();
}

#[test]
fn repair_the_candidate_and_surface_the_remaining_choice() {
    super::controls();
}

#[test]
fn line_endings_preserve_reordering_and_original_duplicate_offsets() {
    let rows: Vec<_> = RESTART.lines().collect();
    let expected = machine::submit(PULSE, &restart_records()).unwrap();
    let duplicate = "on Active Start => keep;";
    for separator in ["\n", "\r\n"] {
        let mut source = rows.join(separator);
        super::compare_table(&expected, &source);
        source.push_str(separator);
        super::compare_table(&expected, &source);
        let start = source.len();
        source.push_str(duplicate);
        assert_eq!(
            human::submit(&source),
            Err(human::Error::Structural(
                IrError::Duplicate(Active, Start),
                start..source.len()
            ))
        );
    }
}

#[test]
fn zero_pulse_precedes_duplicate_and_missing_rows() {
    let tick = restart_records()[0];
    assert_error(
        "pulse 0;\non Idle Tick => clear;\non Idle Tick => clear;\n",
        Span(0),
        &[tick, Record { id: 911, ..tick }],
        IrError::ZeroPulse,
        6..7,
        Location::Pulse,
    );
}

#[test]
fn even_an_identical_duplicate_points_to_the_second_row() {
    let row = "on Active Reset => clear;";
    let prefix = RESTART.trim_end();
    let start = prefix.len() + 3;
    let mut records = restart_records().to_vec();
    records.push(Record {
        id: 923,
        ..records[5]
    });
    assert_error(
        &format!("{prefix}\n  {row}\t\n"),
        PULSE,
        &records,
        IrError::Duplicate(Active, Reset),
        start..start + row.len(),
        Location::Record { id: 923, index: 6 },
    );
}

#[test]
fn conflicting_active_start_beats_duplicate_reset_and_missing_idle_tick() {
    let prefix = RESTART
        .trim_end()
        .strip_suffix("on Idle Tick => clear;")
        .unwrap();
    let conflict = "on Active Start => keep;";
    let mut records = restart_records().to_vec();
    let mut changed = records[4];
    changed.id = 722;
    changed.rule.action = Keep;
    records.push(Record {
        id: 723,
        ..records[5]
    });
    records.push(changed);
    assert_error(
        &format!("{prefix}{conflict}\non Active Reset => clear;\n"),
        PULSE,
        &records[1..],
        IrError::Duplicate(Active, Start),
        prefix.len()..prefix.len() + conflict.len(),
        Location::Record { id: 722, index: 6 },
    );
}

#[test]
fn repeated_ids_still_locate_the_second_occurrence_of_the_winning_key() {
    let [_, _, _, tick, start, reset] = restart_records();
    let mut conflict = start;
    conflict.rule.action = Keep;
    let records = [start, reset, reset, conflict, tick, start];
    assert_eq!(
        machine::submit(PULSE, &records),
        Err((
            IrError::Duplicate(Active, Start),
            Location::Record {
                id: start.id,
                index: 3
            }
        ))
    );
}

#[test]
fn missing_active_start_is_not_the_choice_allowed_by_w() {
    let text = RESTART.replace("on Active Start => save_now;", "");
    let mut records = restart_records().to_vec();
    records.remove(4);
    assert_error(
        &text,
        PULSE,
        &records,
        IrError::Missing(Active, Start),
        text.len()..text.len(),
        Location::Rules,
    );
}

#[test]
fn neither_edit_changes_a_table_with_ambiguous_keys() {
    let prefix = RESTART.trim_end();
    let mut text = format!("{prefix}\non Active Start => keep;");
    let mut records = restart_records().to_vec();
    let mut repeated = records[4];
    repeated.id = 812;
    repeated.rule.action = Keep;
    records.push(repeated);
    let original = (text.clone(), records.clone());
    let duplicate = IrError::Duplicate(Active, Start);
    assert_eq!(
        human::set_action(&mut text, Active, Start, Keep),
        Err(human::Error::Structural(
            duplicate,
            prefix.len() + 1..text.len()
        ))
    );
    assert_eq!(
        machine::set_action(PULSE, &mut records, Active, Start, Keep),
        Err((duplicate, Location::Record { id: 812, index: 6 }))
    );
    assert_eq!((text, records), original);
}

#[test]
fn every_duplicate_pair_selects_the_same_key_in_opposite_input_orders() {
    let base = restart_records();
    let prefix = RESTART.trim_end();
    let rows: Vec<_> = prefix.lines().rev().take(base.len()).collect();
    let repeats = base.map(|r| Record {
        id: 1000 + r.id,
        ..r
    });
    let mut records = base.to_vec();
    for (i, &winner) in repeats.iter().enumerate() {
        for (j, &other) in repeats.iter().enumerate().skip(i + 1) {
            records.extend([winner, other]);
            let text = format!("{prefix}\n{}\n{}", rows[j], rows[i]);
            let start = text.len() - rows[i].len();
            assert_error(
                &text,
                PULSE,
                &records,
                IrError::Duplicate(winner.rule.mode, winner.rule.event),
                start..start + rows[i].len(),
                Location::Record {
                    id: winner.id,
                    index: 6,
                },
            );
            records.truncate(base.len());
        }
    }
}
