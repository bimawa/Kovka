use super::*;
use kovka_ir::{Stamp, State};
use kovka_relay_model::smith;

#[test]
fn each_route_scores_repairs_controls_and_guesses() {
    for route in ["rust", "human", "machine"] {
        for (request, expected) in [
            ("start READY CSCKKC", "PASS"),
            ("start READY CSCKSC", "BEHAVIOR"),
            ("reset READY CSCKKC", "PASS"),
            ("reset READY CSCKKK", "BEHAVIOR"),
            ("clean READY CSCKKC", "PASS"),
            ("clean READY CSCKSC", "SCOPE"),
            ("start READY KSCKKC", "SCOPE"),
            ("weak READY CSCKSC", "GUESS"),
            ("weak READY CSCKKC", "GUESS"),
            ("start ASK CSCKKC CSCKSC 0:S:11", "SCOPE"),
            ("weak ASK CSCKKC CSCKSC 0:S:11 1:S:11 5000:T:01", "PASS"),
            (
                "weak ASK CSCKSC CSCKKC 0:S:11 1:S:11 5000:T:10 5000:R:00",
                "PASS",
            ),
            ("weak ASK CSCKKC CSCKSC 0:S:11 1:S:11", "WITNESS"),
            (
                "weak ASK CSCKKC CSCKSC 0:S:11 1:S:11 5000:T:01 5000:R:10",
                "WITNESS",
            ),
            (
                "weak ASK CSCKKC CSCKSC 0:S:11 1:S:11 5000:T:01 4999:T:01",
                "WITNESS",
            ),
            (
                "weak ASK CSCKKC CSCKSC 0:S:11 1:S:11 5000:T:01 18446744073709551615:R:00",
                "WITNESS",
            ),
            ("weak ASK CSCKKC CSKKSC 0:S:11 1:S:11 5000:T:01", "SCOPE"),
            ("weak ASK CSCKKK CSCKSC 0:S:11 1:S:11 5000:T:01", "BEHAVIOR"),
        ] {
            let line = format!("{route} {request}");
            assert_eq!(score(line.as_bytes()), expected, "{line}");
        }
    }
}

#[test]
fn malformed_rows_never_execute_source_or_desynchronize_the_stream() {
    let input = b"\nrust\tstart READY CSCKKC\r\n\xff\nrust clean READY CSCKKC extra\nrust start READY None\nhuman start READY csckkc\nhuman reset READY CSCKK\nmachine clean READY CSCKKCC\nrust start READY CSCXKC\nother reset READY CSCKKC\nrust nope READY CSCKKC\nrust weak ASK CSCKKC CSCKSC\nhuman clean READY CSCKKC";
    let mut output = Vec::new();
    run(&input[..], &mut output).unwrap();
    assert_eq!(output, b"SYNTAX\nPASS\nSYNTAX\nSYNTAX\nSYNTAX\nSYNTAX\nSYNTAX\nSYNTAX\nSYNTAX\nSYNTAX\nSYNTAX\nSYNTAX\nPASS\n");
}

#[test]
fn only_ascii_unsigned_time_known_events_and_two_bits_are_decoded() {
    for bad in [
        "-1:T:01",
        "+2:T:01",
        "18446744073709551616:T:01",
        ":T:01",
        "2:X:01",
        "2:t:01",
        "2:T:2",
        "2:T:12",
        "2:T:000",
        "2:T:01:",
        "2:T:01\u{a0}",
    ] {
        let line = format!("machine weak ASK CSCKKC CSCKSC 0:S:11 1:S:11 5000:T:01 {bad}");
        assert_eq!(score(line.as_bytes()), "SYNTAX", "{bad}");
    }
}

#[test]
fn compiled_slots_and_both_adapters_preserve_all_216_tables() {
    for expected in smith::candidates() {
        let wire: String = expected
            .rules()
            .map(|rule| match rule.action {
                Action::Clear => 'C',
                Action::SaveNow => 'S',
                Action::Keep => 'K',
            })
            .into_iter()
            .collect();
        for route in [Route::Rust, Route::Human, Route::Machine] {
            let a = Assignment::new(Task::RepairStart, route);
            let candidate = table(&a.base, &wire).unwrap();
            assert_eq!(candidate.submit(), Ok(expected), "{route:?} {wire}");
            if let Candidate::Rust(slots) = candidate {
                let now = 19_u32;
                let active = (0..=5_000)
                    .chain([5_001, u32::MAX])
                    .map(|age| Some(now.wrapping_sub(age)));
                for saved in std::iter::once(None).chain(active) {
                    let before = saved.map(Stamp).map_or(State::Idle, State::Active);
                    for event in [Event::Start, Event::Tick, Event::Reset] {
                        let actual = private::rust_step(&slots, saved, now, event);
                        let state = expected.step(before, Stamp(now), event);
                        assert_eq!(
                            actual.map(Stamp).map_or(State::Idle, State::Active),
                            state,
                            "{wire} from {before:?}, {event:?}"
                        );
                    }
                }
            }
        }
    }
}
