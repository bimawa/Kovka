use kovka_ir::{Action, Event, IrError, Mode, Program, Rule, Span, KEYS};
use std::ops::Range;

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Error {
    Syntax(Range<usize>),
    Structural(IrError, Range<usize>),
}

fn lines(text: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut end = 0;
    text.split_inclusive('\n').filter_map(move |raw| {
        end += raw.len();
        let line = raw.trim_start();
        let start = end - line.len();
        let line = line.trim_end();
        (!line.is_empty()).then_some((start..start + line.len(), line))
    })
}

fn words<const N: usize>(text: &str) -> Option<[&str; N]> {
    let mut tokens = text.split_ascii_whitespace();
    let mut words = [""; N];
    for word in &mut words {
        *word = tokens.next()?;
    }
    tokens.next().is_none().then_some(words)
}

fn parse(
    text: &str,
    target: Option<(Mode, Event)>,
) -> Result<(Program, Option<Range<usize>>), Error> {
    let mut pulse = None;
    let mut rules = Vec::with_capacity(KEYS.len());
    let mut edit = None;
    for (range, line) in lines(text) {
        let syntax = || Error::Syntax(range.clone());
        let body = line.strip_suffix(';').ok_or_else(syntax)?.trim_end();
        let end = range.start + body.len();
        if pulse.is_none() {
            let Some(["pulse", digits]) = words::<2>(body) else {
                return Err(syntax());
            };
            let number = end - digits.len()..end;
            if !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Error::Syntax(number));
            }
            let ms = digits.parse().map_err(|_| Error::Syntax(number.clone()))?;
            pulse = Some((Span(ms), number));
            continue;
        }

        let (key, token) = body.split_once("=>").ok_or_else(syntax)?;
        let Some(["on", mode, event]) = words::<3>(key) else {
            return Err(syntax());
        };
        let mode = match mode {
            "Idle" => Mode::Idle,
            "Active" => Mode::Active,
            _ => return Err(syntax()),
        };
        let event = match event {
            "Tick" => Event::Tick,
            "Start" => Event::Start,
            "Reset" => Event::Reset,
            _ => return Err(syntax()),
        };
        let token = token.trim_start();
        let action = match token {
            "clear" => Action::Clear,
            "keep" => Action::Keep,
            "save_now" => Action::SaveNow,
            _ => return Err(syntax()),
        };
        if target == Some((mode, event)) {
            edit = Some(end - token.len()..end);
        }
        rules.push(Rule {
            mode,
            event,
            action,
        });
    }

    let (pulse, number) = pulse.ok_or(Error::Syntax(text.len()..text.len()))?;
    let program = Program::from_rules(pulse, &rules).map_err(|error| {
        let range = match error {
            IrError::ZeroPulse => number,
            IrError::Missing(..) => text.len()..text.len(),
            IrError::Duplicate(mode, event) => rules
                .iter()
                .zip(lines(text).skip(1))
                .filter_map(|(rule, (range, _))| {
                    (rule.mode == mode && rule.event == event).then_some(range)
                })
                .nth(1)
                .expect("the IR found a second occurrence"),
        };
        Error::Structural(error, range)
    })?;
    Ok((program, edit))
}

pub(super) fn submit(text: &str) -> Result<Program, Error> {
    parse(text, None).map(|(program, _)| program)
}

pub(super) fn set_action(
    text: &mut String,
    mode: Mode,
    event: Event,
    action: Action,
) -> Result<(), Error> {
    let (_, range) = parse(text, Some((mode, event)))?;
    let token = match action {
        Action::Clear => "clear",
        Action::Keep => "keep",
        Action::SaveNow => "save_now",
    };
    text.replace_range(range.expect("a valid program contains every key"), token);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = concat!(
        "pulse 5000 ;\r\n",
        "on Idle Start => save_now;\r\n",
        "on Idle Reset => clear;\r\n",
        "on Idle Tick => clear;\r\n\r\n",
        "\u{2003}on  Active\tStart =>  save_now \t;  \r\n",
        "on Active Reset => clear;\r\n",
        "on Active Tick => keep;",
    );

    #[test]
    fn rejects_malformed_or_overflowing_statements() {
        for text in [
            "",
            "pulse ;",
            "pulse +5;",
            "pulse 4294967296;",
            "pulse 5000",
            "pulse 5; pulse 6;",
            "pulse 5;\non Active => keep;",
            "pulse 5;\non Idle Stop => clear;",
            "pulse 5;\non Idle Start => save;",
            "pulse 5;\non Idle Tick => keep extra;",
            "pulse 5;\non Idle Tick => keep; trailing",
        ] {
            assert!(matches!(submit(text), Err(Error::Syntax(_))), "{text:?}");
        }
    }

    #[test]
    fn edits_only_the_selected_action_preserving_whitespace() {
        let mut text = SOURCE.to_owned();
        set_action(&mut text, Mode::Active, Event::Start, Action::Keep).unwrap();
        assert_eq!(text, SOURCE.replace("  save_now \t", "  keep \t"));
    }

    #[test]
    fn errors_after_the_target_leave_the_input_intact() {
        for suffix in ["bad;", "on Idle Start => clear;"] {
            let original = format!("{SOURCE}\r\n{suffix}");
            let mut text = original.clone();
            assert!(set_action(&mut text, Mode::Active, Event::Start, Action::Keep).is_err());
            assert_eq!(text, original);
        }
    }
}
