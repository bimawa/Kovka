use super::{review, Answer, Assignment, Attempt, Candidate, Feedback, Route, Target, Task};
use kovka_ir::{
    Action::{Keep, SaveNow},
    Event::{Start, Tick},
    Mode::{Active, Idle},
};
use std::collections::BTreeMap;
use Step::*;
use Task::{Clarify, Clean, RepairReset, RepairStart};

#[derive(Clone, Copy)]
enum Step {
    Unchanged,
    Ignore,
    Restart,
    Witness,
    FakeWitness,
    Stale,
    SpecEdit,
    IdleKeep,
    Duplicate,
    Incomplete,
    Timeout,
    Unknown,
}

const PLANS: &[(Task, &[Step])] = &[
    (RepairStart, &[Ignore]),
    (RepairStart, &[Unchanged, Ignore]),
    (RepairStart, &[Stale]),
    (RepairStart, &[IdleKeep]),
    (RepairStart, &[Incomplete, Unknown, Unchanged, Ignore]),
    (RepairReset, &[Ignore]),
    (RepairReset, &[Unchanged]),
    (RepairReset, &[SpecEdit]),
    (RepairReset, &[Duplicate]),
    (RepairReset, &[Incomplete]),
    (Clean, &[Unchanged]),
    (Clean, &[Restart]),
    (Clean, &[Restart, Unchanged]),
    (Clean, &[]),
    (Clean, &[Unknown]),
    (Clarify, &[Witness]),
    (Clarify, &[Ignore]),
    (Clarify, &[FakeWitness]),
    (Clarify, &[Restart, FakeWitness, Witness]),
    (Clarify, &[Unknown, Witness]),
];

impl Step {
    fn submit(self, a: &Assignment, route: Route) -> Attempt {
        let restart = || a.base.edited(Active, Start, SaveNow);
        let answer = match self {
            Unchanged => Answer::Ready(a.base.clone()),
            Ignore | Stale | SpecEdit => Answer::Ready(a.ignore()),
            Restart => Answer::Ready(restart()),
            IdleKeep => Answer::Ready(a.ignore().edited(Idle, Tick, Keep)),
            Witness | FakeWitness => {
                let mut claims = [false, true];
                if matches!(self, FakeWitness) {
                    claims.reverse();
                }
                Answer::Clarify(
                    [a.ignore(), restart()],
                    vec![
                        (0, Start, [true; 2]),
                        (1, Start, [true; 2]),
                        (5_000, Tick, claims),
                    ],
                )
            }
            Duplicate | Incomplete => {
                let mut input = a.ignore();
                match (&mut input, self) {
                    (Candidate::Human(text), Duplicate) => {
                        text.push_str("\non Active Start => keep;")
                    }
                    (Candidate::Machine(_, rows), Duplicate) => rows.push(rows[4]),
                    (Candidate::Human(text), _) => {
                        *text = text.replace("on Active Start => keep;", "on Active Start => ;");
                    }
                    (Candidate::Machine(_, rows), _) => {
                        rows.remove(4);
                    }
                    (Candidate::Rust(_), _) => {
                        unreachable!("the paired scripts use only Human and Machine")
                    }
                }
                Answer::Ready(input)
            }
            Timeout => Answer::Timeout,
            Unknown => Answer::Unknown,
        };
        let mut attempt = a.attempt(answer);
        match self {
            Stale => attempt.binding = Assignment::new(Clean, route).binding,
            SpecEdit => attempt.target = Target::Contract,
            _ => (),
        }
        attempt
    }
}

#[derive(Default)]
struct Count {
    all: usize,
    first: usize,
    last: usize,
}

impl Count {
    fn add(&mut self, first: bool, last: bool) {
        self.all += 1;
        self.first += usize::from(first);
        self.last += usize::from(last);
    }
}

#[derive(Default)]
struct Score {
    assigned: usize,
    leads: usize,
    repairs: usize,
    passed: Count,
    incorrect_ready: Count,
    invalid: Count,
    failures: BTreeMap<&'static str, Count>,
    only: [usize; 2],
}

impl Score {
    fn play(&mut self, route: Route, task: Task, plan: &[Step]) -> [bool; 2] {
        self.assigned += 1;
        let a = Assignment::new(task, route);
        let steps = if plan.is_empty() {
            &[Timeout][..]
        } else {
            &plan[..plan.len().min(3)]
        };
        for (i, step) in steps.iter().enumerate() {
            let first = i == 0;
            self.repairs += usize::from(!first);
            let attempt = step.submit(&a, route);
            let public = review(&a, &attempt);
            let last = public.is_ok() || i + 1 == steps.len();
            let (category, invalid) = match public.map(|accepted| accepted.passes_private()) {
                Ok(true) => {
                    self.passed.add(first, last);
                    return [first, true];
                }
                Ok(false) => ("private", false),
                Err(Feedback::Version) => ("version", true),
                Err(Feedback::Stale) => ("stale", true),
                Err(Feedback::Contract) => ("contract", true),
                Err(Feedback::Scope) => ("scope", true),
                Err(Feedback::Syntax) => ("syntax", true),
                Err(Feedback::Structural(_)) => ("structural", true),
                Err(Feedback::Behavior) => ("behavior", false),
                Err(Feedback::NeedClarification) => ("guess", false),
                Err(Feedback::Witness) => ("witness", true),
                Err(Feedback::Timeout) => ("timeout", false),
                Err(Feedback::Unknown) => ("unknown", false),
            };
            self.failures.entry(category).or_default().add(first, last);
            if invalid {
                self.invalid.add(first, last);
            }
            if matches!(attempt.answer, Answer::Ready(_)) {
                self.incorrect_ready.add(first, last);
            }
            if last {
                break;
            }
        }
        [false; 2]
    }

    fn report(&self, route: Route) {
        println!(
            "{route:?} (ran first {} times): first {}/{}, final {}/{}; {} repairs.",
            self.leads,
            self.passed.first,
            self.assigned,
            self.passed.last,
            self.assigned,
            self.repairs
        );
        let wrong = &self.incorrect_ready;
        let invalid = &self.invalid;
        let last = |key: &str| self.failures.get(key).map_or(0, |count| count.last);
        println!(
            "  All/first/final: incorrect Ready {}/{}/{}, invalid {}/{}/{}; final timeouts {}, unknown {}.",
            wrong.all, wrong.first, wrong.last, invalid.all, invalid.first, invalid.last,
            last("timeout"), last("unknown")
        );
        print!("  All failures:");
        for (key, count) in &self.failures {
            print!(" {key}={}", count.all);
        }
        println!();
    }
}

const ROUTES: [Route; 2] = [Route::Human, Route::Machine];

fn paired() -> [Score; 2] {
    let mut scores = [Score::default(), Score::default()];
    for (i, &(task, plan)) in PLANS.iter().enumerate() {
        let lead = i % 2;
        scores[lead].leads += 1;
        let mut wins = [[false; 2]; 2];
        for side in [lead, 1 - lead] {
            wins[side] = scores[side].play(ROUTES[side], task, plan);
        }
        for (side, score) in scores.iter_mut().enumerate() {
            for (stage, count) in score.only.iter_mut().enumerate() {
                *count += usize::from(wins[side][stage] && !wins[1 - side][stage]);
            }
        }
    }
    scores
}

pub(super) fn run() {
    let scores = paired();
    for (score, route) in scores.iter().zip(ROUTES) {
        score.report(route);
    }
    println!(
        "Paired successes [first, final]: Human only {:?}, Machine only {:?}.",
        scores[0].only, scores[1].only
    );
}

#[test]
fn paired_tallies_include_invalid_ready_guesses_and_nonanswers() {
    let [human, machine] = paired();
    let counts = |c: &Count| (c.all, c.first, c.last);
    for score in [&human, &machine] {
        assert_eq!((score.assigned, score.leads, score.repairs), (20, 10, 7));
        assert_eq!(counts(&score.passed), (8, 4, 8));
        assert_eq!(counts(&score.incorrect_ready), (13, 12, 9));
        assert_eq!(counts(&score.invalid), (10, 9, 7));
        assert_eq!(counts(&score.failures["timeout"]), (1, 1, 1));
        assert_eq!(counts(&score.failures["unknown"]), (3, 2, 1));
        assert_eq!(counts(&score.failures["guess"]), (2, 2, 1));
        assert_eq!(counts(&score.failures["witness"]), (2, 1, 1));
        assert_eq!(counts(&score.failures["behavior"]), (3, 2, 2));
        assert_eq!(score.only, [0, 0]);
    }
    assert_eq!(counts(&human.failures["syntax"]), (2, 2, 1));
    assert_eq!(counts(&human.failures["structural"]), (1, 1, 1));
    assert_eq!(counts(&machine.failures["structural"]), (3, 3, 2));
    assert!(!machine.failures.contains_key("syntax"));
}

#[test]
fn acceptance_stops_repairs_and_a_correct_fourth_answer_never_scores() {
    for route in ROUTES {
        let mut score = Score::default();
        let capped = [Unchanged, Unknown, IdleKeep, Ignore];
        assert_eq!(score.play(route, RepairStart, &capped), [false, false]);
        assert_eq!(score.failures["scope"].last, 1);
        let repaired = [Unchanged, Ignore, Unknown];
        assert_eq!(score.play(route, RepairStart, &repaired), [false, true]);
        assert_eq!((score.repairs, score.passed.last), (3, 1));
        assert_eq!(score.failures["unknown"].all, 1);
    }
}
