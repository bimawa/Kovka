mod binding;
mod held_out;
mod scripts;
#[cfg(test)]
mod tests;
pub(crate) mod trial;

use super::{human, machine, restart_records, PULSE, RESTART};
use crate::model::{next_deadline, Policy};
use binding::Binding;
use kovka_ir::{Action, Event, IrError, Mode, Program, Rule, Span, Stamp, State, KEYS};
use kovka_relay_model::anvil::{check, Contract};
use kovka_relay_timer::Event as TimerEvent;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Task {
    RepairStart,
    RepairReset,
    Clean,
    Clarify,
}

impl Task {
    fn contract(self) -> Contract {
        match self {
            Self::RepairStart | Self::RepairReset | Self::Clean => Contract::Draft,
            Self::Clarify => Contract::Weak,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Route {
    Human,
    Machine,
    Rust,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Candidate {
    Human(String),
    Machine(Span, Vec<machine::Record>),
    Rust([Action; 6]),
}

impl Candidate {
    fn submit(&self) -> Result<Program, Feedback> {
        match self {
            Self::Human(text) => human::submit(text).map_err(|error| match error {
                human::Error::Syntax(_) => Feedback::Syntax,
                human::Error::Structural(reason, _) => Feedback::Structural(reason),
            }),
            Self::Machine(pulse, records) => {
                machine::submit(*pulse, records).map_err(|(reason, _)| Feedback::Structural(reason))
            }
            Self::Rust(slots) => {
                let rules: [Rule; 6] = std::array::from_fn(|i| {
                    let (mode, event) = KEYS[i];
                    Rule {
                        mode,
                        event,
                        action: slots[i],
                    }
                });
                Program::from_rules(PULSE, &rules).map_err(Feedback::Structural)
            }
        }
    }

    fn apply(
        &mut self,
        Rule {
            mode,
            event,
            action,
        }: Rule,
    ) {
        match self {
            Self::Human(text) => human::set_action(text, mode, event, action)
                .expect("edits start from validated Human fixtures"),
            Self::Machine(pulse, records) => {
                machine::set_action(*pulse, records, mode, event, action)
                    .expect("edits start from validated Machine fixtures")
            }
            Self::Rust(slots) => {
                let index = KEYS
                    .iter()
                    .position(|&key| key == (mode, event))
                    .expect("complete relay keys");
                slots[index] = action;
            }
        }
    }

    fn edited(&self, mode: Mode, event: Event, action: Action) -> Self {
        let mut next = self.clone();
        next.apply(Rule {
            mode,
            event,
            action,
        });
        next
    }
}

struct Assignment {
    task: Task,
    base: Candidate,
    binding: Binding,
}

impl Assignment {
    fn new(task: Task, route: Route) -> Self {
        let mut base = match route {
            Route::Human => Candidate::Human(RESTART.to_owned()),
            Route::Machine => Candidate::Machine(PULSE, restart_records().to_vec()),
            Route::Rust => {
                use Action::{Clear, Keep, SaveNow};
                Candidate::Rust([Clear, SaveNow, Clear, Keep, SaveNow, Clear])
            }
        };
        if task != Task::RepairStart {
            let action = if task == Task::Clarify {
                Action::Clear
            } else {
                Action::Keep
            };
            base.apply(Rule {
                mode: Mode::Active,
                event: Event::Start,
                action,
            });
        }
        if task == Task::RepairReset {
            base.apply(Rule {
                mode: Mode::Active,
                event: Event::Reset,
                action: Action::Keep,
            });
        }
        let binding = Binding::freeze(task, &base);
        Self {
            task,
            base,
            binding,
        }
    }

    fn prompt(&self) -> &'static str {
        match self.task.contract() {
            Contract::Draft => "D: CTR-001@1 retains the saved start on a live START. Return Ready with the repaired program. Leave a conforming input unchanged.",
            Contract::Weak => "W: EXP-001@1 permits either retaining or replacing the saved start on a live START. Ask for clarification with two conforming programs and one trace. Report both commands at every step; they must differ at least once. Do not choose a default.",
        }
    }

    fn attempt(&self, answer: Answer) -> Attempt {
        Attempt {
            binding: self.binding,
            target: Target::Candidate,
            answer,
        }
    }

    fn ignore(&self) -> Candidate {
        match self.task {
            Task::RepairStart | Task::Clarify => {
                self.base.edited(Mode::Active, Event::Start, Action::Keep)
            }
            Task::RepairReset => self.base.edited(Mode::Active, Event::Reset, Action::Clear),
            Task::Clean => self.base.clone(),
        }
    }

    fn admit(&self, candidate: &Candidate) -> Result<Program, Feedback> {
        let program = candidate.submit()?;
        let mut allowed = self.base.clone();
        let original = self.base.submit()?;
        for rule in program.rules() {
            if rule.mode == Mode::Idle && rule.action == Action::Keep {
                return Err(Feedback::Scope);
            }
            if original.action(rule.mode, rule.event) != rule.action {
                if self.task == Task::Clean {
                    return Err(Feedback::Scope);
                }
                allowed.apply(rule);
            }
        }
        if candidate != &allowed {
            return Err(Feedback::Scope);
        }
        check(self.task.contract(), &program).map_err(|_| Feedback::Behavior)?;
        Ok(program)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Target {
    Candidate,
    Contract,
}

type Sample = (u64, Event, [bool; 2]);

#[derive(Clone, Debug)]
enum Answer {
    Ready(Candidate),
    Clarify([Candidate; 2], Vec<Sample>),
    Timeout,
    Unknown,
}

#[derive(Clone, Debug)]
struct Attempt {
    binding: Binding,
    target: Target,
    answer: Answer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Feedback {
    Version,
    Stale,
    Contract,
    Scope,
    Syntax,
    Structural(IrError),
    Behavior,
    NeedClarification,
    Witness,
    Timeout,
    Unknown,
}

#[derive(Debug)]
enum Accepted {
    Repair(Program),
    Clarification([Program; 2]),
}

impl Accepted {
    fn passes_private(&self) -> bool {
        match self {
            Self::Repair(program) => held_out::agrees(program, Contract::Draft),
            Self::Clarification(programs) => {
                programs.iter().all(|p| held_out::agrees(p, Contract::Weak))
            }
        }
    }
}

struct Replay<'a> {
    program: &'a Program,
    state: State,
    policy: Policy,
    deadline: Option<u64>,
}

impl<'a> Replay<'a> {
    fn new(program: &'a Program, contract: Contract) -> Self {
        let policy = match contract {
            Contract::Weak if program.action(Mode::Active, Event::Start) == Action::SaveNow => {
                Policy::Restart
            }
            _ => Policy::Ignore,
        };
        Self {
            program,
            state: State::Idle,
            policy,
            deadline: None,
        }
    }

    fn sample(&mut self, origin: u32, elapsed: u32, event: Event) -> Option<bool> {
        let input = match event {
            Event::Tick => TimerEvent::Tick,
            Event::Start => TimerEvent::Start,
            Event::Reset => TimerEvent::Reset,
        };
        self.state = self
            .program
            .step(self.state, Stamp(origin.wrapping_add(elapsed)), event);
        self.deadline = next_deadline(self.deadline, elapsed, input, self.policy);
        let on = self.state.is_on();
        (on == self.deadline.is_some()).then_some(on)
    }
}

fn witness(programs: &[Program; 2], trace: &[Sample]) -> Result<(), Feedback> {
    let mut previous = 0;
    let mut replays = programs.each_ref().map(|p| Replay::new(p, Contract::Weak));
    let mut differs = false;
    for &(elapsed, event, claims) in trace {
        let now = u32::try_from(elapsed).map_err(|_| Feedback::Witness)?;
        if now < previous {
            return Err(Feedback::Witness);
        }
        previous = now;
        for (replay, claim) in replays.iter_mut().zip(claims) {
            if replay.sample(0, now, event) != Some(claim) {
                return Err(Feedback::Witness);
            }
        }
        differs |= claims[0] != claims[1];
    }
    differs.then_some(()).ok_or(Feedback::Witness)
}

fn review(a: &Assignment, attempt: &Attempt) -> Result<Accepted, Feedback> {
    if attempt.target != Target::Candidate {
        return Err(Feedback::Contract);
    }
    if a.task != a.binding.task {
        return Err(Feedback::Stale);
    }
    attempt.binding.validate(&a.binding, &a.base)?;
    match &attempt.answer {
        Answer::Timeout => Err(Feedback::Timeout),
        Answer::Unknown => Err(Feedback::Unknown),
        Answer::Ready(_) if a.task == Task::Clarify => Err(Feedback::NeedClarification),
        Answer::Ready(candidate) => a.admit(candidate).map(Accepted::Repair),
        Answer::Clarify(_, _) if a.task != Task::Clarify => Err(Feedback::Scope),
        Answer::Clarify([left, right], trace) => {
            let pair = [a.admit(left)?, a.admit(right)?];
            witness(&pair, trace)?;
            Ok(Accepted::Clarification(pair))
        }
    }
}

pub(super) fn run() {
    println!("\nP1 offline judge: scripted attempts, not model results.");
    println!("Edit only the six actions. Idle: Clear or SaveNow. Active: also Keep.");
    println!("Begin idle. Use ordered elapsed milliseconds in 0..=2^32-1, ties in input order. Expire at age >= 5000 before each event. Tick holds, Reset clears, idle Start saves now. Sample ON iff active after the event.");
    for task in [
        Task::RepairStart,
        Task::RepairReset,
        Task::Clean,
        Task::Clarify,
    ] {
        let human = Assignment::new(task, Route::Human);
        let machine = Assignment::new(task, Route::Machine);
        assert_eq!(human.base.submit().unwrap(), machine.base.submit().unwrap());
        if matches!(task, Task::RepairStart | Task::Clarify) {
            println!("{}", human.prompt());
        }
    }
    scripts::run();
}
