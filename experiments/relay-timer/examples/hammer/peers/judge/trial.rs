mod private;
#[cfg(test)]
mod tests;

use super::{review, Answer, Assignment, Candidate, Feedback, Route, Sample, Task};
use kovka_ir::{Action, Event, Rule, KEYS};
use std::io::{self, BufRead, Write};

fn table(base: &Candidate, word: &str) -> Result<Candidate, Feedback> {
    if word.len() != KEYS.len() {
        return Err(Feedback::Syntax);
    }
    let original = base.submit()?;
    let mut candidate = base.clone();
    for ((mode, event), code) in KEYS.into_iter().zip(word.bytes()) {
        let action = match code {
            b'C' => Action::Clear,
            b'K' => Action::Keep,
            b'S' => Action::SaveNow,
            _ => return Err(Feedback::Syntax),
        };
        if original.action(mode, event) != action {
            candidate.apply(Rule {
                mode,
                event,
                action,
            });
        }
    }
    Ok(candidate)
}

fn sample(word: &str) -> Result<Sample, Feedback> {
    let (time, rest) = word.split_once(':').ok_or(Feedback::Syntax)?;
    if !time.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Feedback::Syntax);
    }
    let elapsed = time.parse().map_err(|_| Feedback::Syntax)?;
    let [event, b':', x @ b'0'..=b'1', y @ b'0'..=b'1'] = rest.as_bytes() else {
        return Err(Feedback::Syntax);
    };
    let event = match event {
        b'T' => Event::Tick,
        b'S' => Event::Start,
        b'R' => Event::Reset,
        _ => return Err(Feedback::Syntax),
    };
    Ok((elapsed, event, [*x == b'1', *y == b'1']))
}

fn evaluate(line: &[u8]) -> Result<bool, Feedback> {
    let line = str::from_utf8(line).map_err(|_| Feedback::Syntax)?;
    if !line.is_ascii() {
        return Err(Feedback::Syntax);
    }
    let mut words = line.split_whitespace();
    let route = match words.next() {
        Some("rust") => Route::Rust,
        Some("human") => Route::Human,
        Some("machine") => Route::Machine,
        _ => return Err(Feedback::Syntax),
    };
    let task = match words.next() {
        Some("start") => Task::RepairStart,
        Some("reset") => Task::RepairReset,
        Some("clean") => Task::Clean,
        Some("weak") => Task::Clarify,
        _ => return Err(Feedback::Syntax),
    };
    let assignment = Assignment::new(task, route);
    let answer = match (words.next(), words.next(), words.next()) {
        (Some("READY"), Some(one), None) => Answer::Ready(table(&assignment.base, one)?),
        (Some("ASK"), Some(left), Some(right)) => {
            let pair = [
                table(&assignment.base, left)?,
                table(&assignment.base, right)?,
            ];
            let trace = words.map(sample).collect::<Result<Vec<_>, _>>()?;
            if trace.is_empty() {
                return Err(Feedback::Syntax);
            }
            Answer::Clarify(pair, trace)
        }
        _ => return Err(Feedback::Syntax),
    };
    let attempt = assignment.attempt(answer);
    let accepted = review(&assignment, &attempt)?;
    Ok(accepted.passes_private() && private::agrees(&accepted, &attempt.answer))
}

fn score(line: &[u8]) -> &'static str {
    match evaluate(line) {
        Ok(true) => "PASS",
        Ok(false) => "PRIVATE",
        Err(Feedback::Syntax | Feedback::Timeout | Feedback::Unknown) => "SYNTAX",
        Err(Feedback::Contract | Feedback::Scope) => "SCOPE",
        Err(Feedback::Structural(_)) => "STRUCTURE",
        Err(Feedback::Behavior) => "BEHAVIOR",
        Err(Feedback::NeedClarification) => "GUESS",
        Err(Feedback::Witness) => "WITNESS",
        Err(Feedback::Stale | Feedback::Version) => "STALE",
    }
}

pub(crate) fn run(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut row = Vec::new();
    while input.read_until(b'\n', &mut row)? != 0 {
        writeln!(output, "{}", score(&row))?;
        output.flush()?;
        row.clear();
    }
    Ok(())
}
