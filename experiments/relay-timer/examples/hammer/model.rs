use kovka_relay_timer::{Event, RelayTimer, PULSE_MS};

#[derive(Clone, Copy, Debug)]
pub(super) enum Policy {
    Ignore,
    Restart,
}

pub(super) fn next_deadline(
    deadline: Option<u64>,
    elapsed: u32,
    event: Event,
    policy: Policy,
) -> Option<u64> {
    let now = u64::from(elapsed);
    let live = deadline.filter(|&end| now < end);
    match event {
        Event::Reset => None,
        Event::Start if live.is_none() || matches!(policy, Policy::Restart) => {
            Some(now + u64::from(PULSE_MS))
        }
        _ => live,
    }
}

pub(super) fn replay(
    origin: u32,
    trace: &[(u32, Event)],
    policy: Policy,
) -> impl Iterator<Item = (bool, bool)> + '_ {
    let mut reference = RelayTimer::default();
    let mut deadline = None;
    trace.iter().map(move |&(elapsed, event)| {
        let output = reference.observe(origin.wrapping_add(elapsed), event);
        deadline = next_deadline(deadline, elapsed, event, policy);
        (output, deadline.is_some())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kovka_relay_timer::Event::*;

    #[test]
    fn only_restart_extends_the_pulse_even_across_rollover() {
        let trace = [(0, Start), (4_000, Start), (5_000, Tick), (9_000, Tick)];
        let ignore = [(true, true), (true, true), (false, false), (false, false)];
        let restart = [(true, true), (true, true), (false, true), (false, false)];
        for origin in [0, 0xffff_fff0] {
            assert!(
                replay(origin, &trace, Policy::Ignore).eq(ignore),
                "{origin:#x}"
            );
            assert!(
                replay(origin, &trace, Policy::Restart).eq(restart),
                "{origin:#x}"
            );
        }
    }

    #[test]
    fn simultaneous_events_keep_their_input_order() {
        let trace = [(0, Start), (0, Reset), (0, Start)];
        let expected = [(true, true), (false, false), (true, true)];
        for policy in [Policy::Ignore, Policy::Restart] {
            assert!(replay(0, &trace, policy).eq(expected), "{policy:?}");
        }
    }

    #[test]
    fn start_at_expiry_begins_a_full_pulse_without_an_off_sample() {
        let trace = [(0, Start), (5_000, Start), (9_999, Tick), (10_000, Tick)];
        let expected = [(true, true), (true, true), (true, true), (false, false)];
        for policy in [Policy::Ignore, Policy::Restart] {
            assert!(replay(0, &trace, policy).eq(expected), "{policy:?}");
        }
    }
}
