#![no_std]
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stamp(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Span(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Idle,
    Active(Stamp),
}

impl State {
    pub fn is_on(self) -> bool {
        matches!(self, Self::Active(_))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Idle,
    Active,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Tick,
    Start,
    Reset,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Clear,
    Keep,
    SaveNow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rule {
    pub mode: Mode,
    pub event: Event,
    pub action: Action,
}

pub const KEYS: [(Mode, Event); 6] = [
    (Mode::Idle, Event::Tick),
    (Mode::Idle, Event::Start),
    (Mode::Idle, Event::Reset),
    (Mode::Active, Event::Tick),
    (Mode::Active, Event::Start),
    (Mode::Active, Event::Reset),
];

fn index(mode: Mode, event: Event) -> usize {
    match (mode, event) {
        (Mode::Idle, Event::Tick) => 0,
        (Mode::Idle, Event::Start) => 1,
        (Mode::Idle, Event::Reset) => 2,
        (Mode::Active, Event::Tick) => 3,
        (Mode::Active, Event::Start) => 4,
        (Mode::Active, Event::Reset) => 5,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IrError {
    ZeroPulse,
    Missing(Mode, Event),
    Duplicate(Mode, Event),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Program {
    pulse: Span,
    actions: [Action; KEYS.len()],
}

impl Program {
    pub fn from_rules(pulse: Span, rules: &[Rule]) -> Result<Self, IrError> {
        if pulse.0 == 0 {
            return Err(IrError::ZeroPulse);
        }
        let mut actions = [Action::Clear; KEYS.len()];
        let mut counts = [0u8; KEYS.len()];
        for rule in rules {
            let slot = index(rule.mode, rule.event);
            counts[slot] = counts[slot].saturating_add(1);
            actions[slot] = rule.action;
        }
        if let Some(slot) = counts.iter().position(|&n| n > 1) {
            let (mode, event) = KEYS[slot];
            return Err(IrError::Duplicate(mode, event));
        }
        if let Some(slot) = counts.iter().position(|&n| n == 0) {
            let (mode, event) = KEYS[slot];
            return Err(IrError::Missing(mode, event));
        }
        Ok(Self { pulse, actions })
    }

    pub fn pulse(&self) -> Span {
        self.pulse
    }

    pub fn action(&self, mode: Mode, event: Event) -> Action {
        self.actions[index(mode, event)]
    }

    pub fn rules(&self) -> [Rule; 6] {
        KEYS.map(|(mode, event)| Rule {
            mode,
            event,
            action: self.action(mode, event),
        })
    }

    pub fn step(&self, state: State, now: Stamp, event: Event) -> State {
        let state = match state {
            State::Active(saved) if now.0.wrapping_sub(saved.0) >= self.pulse.0 => State::Idle,
            _ => state,
        };
        let mode = match state {
            State::Idle => Mode::Idle,
            State::Active(_) => Mode::Active,
        };
        match self.action(mode, event) {
            Action::Clear => State::Idle,
            Action::Keep => state,
            Action::SaveNow => State::Active(now),
        }
    }
}
