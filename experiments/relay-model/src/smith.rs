use kovka_ir::{Action, Mode, Program, Rule, Span, KEYS};

const IDLE: &[Action] = &[Action::Clear, Action::SaveNow];
const ACTIVE: &[Action] = &[Action::Clear, Action::SaveNow, Action::Keep];

pub fn candidates() -> impl Iterator<Item = Program> {
    let count = IDLE.len().pow(3) * ACTIVE.len().pow(3);
    (0..count).map(|mut index| {
        let rules = KEYS.map(|(mode, event)| {
            let choices = match mode {
                Mode::Idle => IDLE,
                Mode::Active => ACTIVE,
            };
            let action = choices[index % choices.len()];
            index /= choices.len();
            Rule {
                mode,
                event,
                action,
            }
        });
        Program::from_rules(Span(5_000), &rules).expect("Smith must produce a complete relay table")
    })
}
