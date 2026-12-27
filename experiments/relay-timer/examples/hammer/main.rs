#![forbid(unsafe_code)]

mod model;
mod peers;
mod pipeline;
mod search;

use kovka_relay_timer::Event::{self, Start, Tick};
use model::{replay, Policy};
use search::{search, GAPS, MAX_LEN};

fn show(origin: u32, trace: &[(u32, Event)]) {
    println!("  elapsed_ms  clock        Ignore  Restart  event");
    let outputs = replay(origin, trace, Policy::Restart);
    let level = |on| if on { "ON" } else { "OFF" };
    let mut marked = false;
    for (&(elapsed, event), (ignore, restart)) in trace.iter().zip(outputs) {
        let now = origin.wrapping_add(elapsed);
        let mark = if !marked && ignore != restart {
            marked = true;
            "  <- first mismatch"
        } else {
            ""
        };
        let ignore = level(ignore);
        let restart = level(restart);
        println!("  {elapsed:10}  {now:#010x}   {ignore:6}  {restart:7}  {event:?}{mark}");
    }
}

fn main() {
    if std::env::args_os().skip(1).eq(["--trial"]) {
        if peers::judge::trial::run(std::io::stdin().lock(), std::io::stdout().lock()).is_err() {
            std::process::exit(1);
        }
        return;
    }

    println!("CTR-001 draft revision 1: Ignore vs Restart (counterproposal)");
    println!("Compare logical outputs after checking expiry and then applying the event.");
    println!("Search: 1 to {MAX_LEN} events, shortest first; first event at elapsed 0 ms.");
    println!("Then lexicographic (gap, event) order: {GAPS:?} ms; Tick, Start, Reset.");

    for origin in [0, 0xffff_fff0] {
        println!("\nClock origin {origin:#010x}");
        let (visited, witness) = search(origin, Policy::Restart);
        let trace = witness.expect("Ignore vs Restart: no witness within bounds");
        println!("First shortest witness within bounds ({visited} traces visited):");
        show(origin, &trace);

        let (checked, mismatch) = search(origin, Policy::Ignore);
        assert!(mismatch.is_none(), "Ignore control failed: {mismatch:?}");
        println!("Ignore vs Ignore control: no mismatch in all {checked} traces within bounds.");
    }

    println!("\nSeparate replay: START during a pulse");
    let repeat = [(0, Start), (4_000, Start), (5_000, Tick), (9_000, Tick)];
    show(0, &repeat);

    println!("\nSeparate replay: START exactly at expiry");
    let expiry = [(0, Start), (5_000, Start), (9_999, Tick), (10_000, Tick)];
    show(0, &expiry);

    pipeline::run();
    peers::run();
}
