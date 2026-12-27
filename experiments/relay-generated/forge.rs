use kovka_ir::{Action, Event, Mode, Program, Rule};
use std::fmt::Write;

const HEADER: &str = "#[derive(Clone, Copy, Debug)]\npub enum Event { Tick, Start, Reset }\n";

pub fn emit(programs: &[(&'static str, Program)]) -> String {
    let mut source = String::from(HEADER);
    for (name, program) in programs {
        let pulse = program.pulse().0;
        writeln!(
            source,
            "
pub fn {name}(state: &mut Option<u32>, now: u32, event: Event) -> bool {{
    let live = state.filter(|&saved| now.wrapping_sub(saved) < {pulse});
    *state = match (live, event) {{"
        )
        .unwrap();

        let rules = program.rules();
        for (action, result) in [
            (Action::Clear, "None"),
            (Action::Keep, "live"),
            (Action::SaveNow, "Some(now)"),
        ] {
            let mut rows = rules.iter().filter(|rule| rule.action == action);
            if let Some(first) = rows.next() {
                source.push_str("        ");
                source.push_str(pattern(first));
                for row in rows {
                    source.push_str(" | ");
                    source.push_str(pattern(row));
                }
                writeln!(source, " => {result},").unwrap();
            }
        }
        source.push_str("    };\n    state.is_some()\n}\n");
    }
    source
}

fn pattern(rule: &Rule) -> &'static str {
    match (rule.mode, rule.event) {
        (Mode::Idle, Event::Tick) => "(None, Event::Tick)",
        (Mode::Idle, Event::Start) => "(None, Event::Start)",
        (Mode::Idle, Event::Reset) => "(None, Event::Reset)",
        (Mode::Active, Event::Tick) => "(Some(_), Event::Tick)",
        (Mode::Active, Event::Start) => "(Some(_), Event::Start)",
        (Mode::Active, Event::Reset) => "(Some(_), Event::Reset)",
    }
}
