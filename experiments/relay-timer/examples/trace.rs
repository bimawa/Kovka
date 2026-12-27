use kovka_relay_timer::{Event::*, RelayTimer};

fn main() {
    let mut timer = RelayTimer::default();
    println!("CTR-001 draft | repeated START ignored while active");
    println!("elapsed_ms   clock        event   output");
    for (elapsed, event) in [
        (0, Start),
        (1, Tick),
        (4_000, Start),
        (4_999, Tick),
        (5_000, Tick),
    ] {
        let now = 0xffff_fff0_u32.wrapping_add(elapsed);
        let output = if timer.observe(now, event) {
            "ON"
        } else {
            "OFF"
        };
        let label = format!("{event:?}");
        println!("{elapsed:10}   {now:#010x}   {label:7} {output}");
    }
}
