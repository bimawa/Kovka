//! Sampled relay logic for the draft CTR-001 experiment.
//! The caller must observe expiry before a full 32-bit clock cycle elapses.
//! No GPIO, interrupt latency or physical switching behavior is modeled here.

#![no_std]
#![forbid(unsafe_code)]

pub const PULSE_MS: u32 = 5_000;

/// Each Start is a single event, never a continuously asserted input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Tick,
    Start,
    Reset,
}

// @doc-anchor RelayTimer
/// An idle timer has no start timestamp. Boot and reset both enter idle.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RelayTimer {
    started_at: Option<u32>,
}

impl RelayTimer {
    /// Expire first, then process the event. Return the logical output level.
    pub fn observe(&mut self, now_ms: u32, event: Event) -> bool {
        if let Some(start) = self.started_at {
            if now_ms.wrapping_sub(start) >= PULSE_MS {
                self.started_at = None;
            }
        }
        match event {
            Event::Reset => self.started_at = None,
            Event::Start if self.started_at.is_none() => self.started_at = Some(now_ms),
            _ => {}
        }
        self.started_at.is_some()
    }
}
