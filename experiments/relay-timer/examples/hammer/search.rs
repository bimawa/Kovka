use super::model::{replay, Policy};
use kovka_relay_timer::Event::{self, Reset, Start, Tick};

pub(super) const GAPS: [u32; 6] = [0, 1, 4_000, 4_999, 5_000, 5_001];
pub(super) const MAX_LEN: usize = 3;

pub(super) fn search(origin: u32, policy: Policy) -> (usize, Option<Vec<(u32, Event)>>) {
    explore(|trace| {
        replay(origin, trace, policy).any(|(reference, candidate)| reference != candidate)
    })
}

pub(super) fn explore(
    mut differs: impl FnMut(&[(u32, Event)]) -> bool,
) -> (usize, Option<Vec<(u32, Event)>>) {
    let mut visited = 0;
    let mut path = [(0, Tick); MAX_LEN];
    for len in 1..=MAX_LEN {
        let trace = &mut path[..len];
        if find_witness(&mut differs, trace, 0, &mut visited) {
            return (visited, Some(trace.to_vec()));
        }
    }
    (visited, None)
}

fn find_witness(
    differs: &mut impl FnMut(&[(u32, Event)]) -> bool,
    trace: &mut [(u32, Event)],
    step: usize,
    visited: &mut usize,
) -> bool {
    if step == trace.len() {
        *visited += 1;
        return differs(trace);
    }

    let (previous, gaps) = if step == 0 {
        (0, &GAPS[..1])
    } else {
        (trace[step - 1].0, &GAPS[..])
    };
    for &gap in gaps {
        for event in [Tick, Start, Reset] {
            trace[step] = (previous + gap, event);
            if find_witness(differs, trace, step + 1, visited) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGINS: [u32; 2] = [0, 0xffff_fff0];

    #[test]
    fn ignore_exhausts_the_search_without_a_witness() {
        for origin in ORIGINS {
            assert_eq!(search(origin, Policy::Ignore), (1_029, None));
        }
    }

    #[test]
    fn restart_agrees_on_every_one_and_two_event_trace() {
        for origin in ORIGINS {
            for first in [Tick, Start, Reset] {
                for gap in GAPS {
                    for second in [Tick, Start, Reset] {
                        let trace = [(0, first), (gap, second)];
                        assert!(replay(origin, &trace, Policy::Restart).all(|(a, b)| a == b));
                    }
                }
            }
        }
    }

    #[test]
    fn restart_first_differs_at_the_original_expiry() {
        for origin in ORIGINS {
            let (visited, witness) = search(origin, Policy::Restart);
            let trace = witness.expect("restart must differ within three observations");
            assert_eq!(visited, 463);
            assert_eq!(trace, [(0, Start), (1, Start), (5_000, Tick)]);
            let outputs = replay(origin, &trace, Policy::Restart);
            assert!(outputs.eq([(true, true), (true, true), (false, true)]));
        }
    }
}
