use kovka_ir::{Action, Event, IrError, Mode, Program, Rule, Span};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Record {
    pub(super) id: u16,
    pub(super) rule: Rule,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Location {
    Pulse,
    Rules,
    Record { id: u16, index: usize },
}

pub(super) fn set_action(
    pulse: Span,
    records: &mut [Record],
    mode: Mode,
    event: Event,
    action: Action,
) -> Result<(), (IrError, Location)> {
    submit(pulse, records)?;
    let record = records
        .iter_mut()
        .find(|r| (r.rule.mode, r.rule.event) == (mode, event))
        .expect("a valid program contains every key");
    record.rule.action = action;
    Ok(())
}

pub(super) fn submit(pulse: Span, records: &[Record]) -> Result<Program, (IrError, Location)> {
    let rows: Vec<_> = records.iter().map(|record| record.rule).collect();
    Program::from_rules(pulse, &rows).map_err(|error| {
        let at = match error {
            IrError::ZeroPulse => Location::Pulse,
            IrError::Missing(..) => Location::Rules,
            IrError::Duplicate(mode, event) => {
                let (index, duplicate) = records
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| (r.rule.mode, r.rule.event) == (mode, event))
                    .nth(1)
                    .expect("a duplicate key has a second record");
                Location::Record {
                    id: duplicate.id,
                    index,
                }
            }
        };
        (error, at)
    })
}
