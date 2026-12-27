use kovka_relay_timer::{Event::*, RelayTimer};

#[test]
fn boot_and_reset_are_idle() {
    let mut timer = RelayTimer::default();
    assert!(!timer.observe(0, Tick));
    assert!(timer.observe(17, Start));
    assert!(!timer.observe(18, Reset));
    assert!(!timer.observe(19, Tick));
    assert!(timer.observe(20, Start));
}

#[test]
fn a_start_during_a_pulse_does_not_extend_it() {
    let mut timer = RelayTimer::default();
    assert!(timer.observe(0, Start));
    assert!(timer.observe(4_000, Start));
    assert!(timer.observe(4_999, Tick));
    assert!(!timer.observe(5_000, Tick));
    assert!(!timer.observe(5_001, Tick));
}

#[test]
fn a_start_at_expiry_begins_a_fresh_pulse() {
    let mut timer = RelayTimer::default();
    assert!(timer.observe(100, Start));
    assert!(timer.observe(5_100, Start));
    assert!(timer.observe(10_099, Tick));
    assert!(!timer.observe(10_100, Tick));
}

#[test]
fn a_late_first_poll_still_expires_the_pulse() {
    let mut timer = RelayTimer::default();
    assert!(timer.observe(17, Start));
    assert!(!timer.observe(5_018, Tick));
}

#[test]
fn check_each_millisecond_near_rollover_against_elapsed_time() {
    // Independent elapsed-time oracle on a wider clock, including a full pulse
    // before rollover, a straddling pulse and an expiry precisely at zero.
    for start in [0_u64, 42, (1 << 32) - 5_000, 0xffff_fff0, 0xffff_ffff] {
        for elapsed in (0_u64..=5_001).chain([u32::MAX as u64]) {
            let mut timer = RelayTimer::default();
            assert!(timer.observe(start as u32, Start));
            let now = (start + elapsed) as u32;
            assert_eq!(
                timer.observe(now, Tick),
                elapsed < 5_000,
                "start={start:#x} elapsed={elapsed}"
            );
        }
    }
}

#[test]
fn comparing_raw_deadlines_can_cut_a_pulse_short() {
    let start = 0xffff_fff0_u32;
    let now = start + 1;
    let deadline = start.wrapping_add(5_000);
    let naive_output = now < deadline;
    let mut timer = RelayTimer::default();
    assert!(timer.observe(start, Start));
    assert!(!naive_output);
    assert!(timer.observe(now, Tick));
}
