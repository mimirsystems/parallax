//! Whether an Activity's Choreographer loop keeps posting vsyncs.
//!
//! The loop used to re-post every vsync for as long as the Activity was resumed: two JNI crossings at
//! 60-120 Hz on a static screen, and no chance for an LTPO display to drop its rate. It now parks after
//! a frame in which GPUI neither presented nor asked for another (`wake`: GPUI's frame waker and
//! `schedule_frame`, and Java's input, insets and surface events), as X11's refresh timer parks (patch
//! 0133) and macOS pauses its display link. One status value; every transition is a method here.
//! GPUI asks again itself (its invalidator wakes the platform after a frame that left work, and timers
//! wake it the same way), so a parked loop misses nothing it was going to do.

use std::sync::Mutex;

/// Where one Activity's frame loop is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Status {
    /// Not resumed: no callback is posted, and wakes are noted nowhere (the resume posts).
    Stopped,
    /// Resumed and posting: the next vsync runs a frame.
    Running,
    /// Resumed but idle: its last frame presented nothing and asked for nothing, so no callback is
    /// posted until something wakes it.
    Parked,
}

/// One Activity's frame demand, shared between the window (which presents and is woken, possibly off
/// the main thread by GPUI's frame waker) and the vsync tick (which begins and finishes frames).
/// A mutex, not cells: a wake racing the tick's park must not be lost between the two.
#[derive(Debug)]
pub(crate) struct FrameDemand {
    state: Mutex<Demand>,
}

#[derive(Debug)]
struct Demand {
    status: Status,
    /// GPUI presented since the current tick began.
    presented: bool,
    /// GPUI (or a wake) asked for a frame since the current tick began.
    woken: bool,
}

impl Default for FrameDemand {
    fn default() -> Self {
        Self {
            state: Mutex::new(Demand {
                status: Status::Stopped,
                presented: false,
                woken: false,
            }),
        }
    }
}

impl FrameDemand {
    /// The Activity resumed: post a frame. Re-entering `Running` resets nothing.
    /// Returns whether the caller should post a Choreographer callback.
    pub(crate) fn resume(&self) -> bool {
        let mut state = self.lock();
        match state.status {
            Status::Running => false,
            Status::Stopped | Status::Parked => {
                state.status = Status::Running;
                state.presented = false;
                state.woken = false;
                true
            }
        }
    }

    /// The Activity paused: post nothing, and forget the tick in flight.
    pub(crate) fn stop(&self) {
        let mut state = self.lock();
        state.status = Status::Stopped;
        state.presented = false;
        state.woken = false;
    }

    /// Something wants a frame (GPUI's waker or `schedule_frame`, an input or surface event):
    /// a parked loop starts again. Returns whether the caller should post a callback now.
    pub(crate) fn wake(&self) -> bool {
        let mut state = self.lock();
        match state.status {
            Status::Stopped => false,
            Status::Running => {
                state.woken = true;
                false
            }
            Status::Parked => {
                state.status = Status::Running;
                state.woken = true;
                true
            }
        }
    }

    /// A vsync tick begins: what happened before it was served by it.
    pub(crate) fn begin_frame(&self) {
        let mut state = self.lock();
        if state.status != Status::Stopped {
            state.status = Status::Running;
            state.presented = false;
            state.woken = false;
        }
    }

    /// GPUI presented during this tick.
    pub(crate) fn presented(&self) {
        self.lock().presented = true;
    }

    /// The tick ends: park unless GPUI presented, was woken during the tick, or `must_continue`
    /// (a surface recovering on its backoff, which no wake would revisit in time).
    /// Returns whether the caller should post the next vsync.
    pub(crate) fn finish_frame(&self, must_continue: bool) -> bool {
        let mut state = self.lock();
        match state.status {
            Status::Stopped => false,
            Status::Running | Status::Parked => {
                if must_continue || state.presented || state.woken {
                    state.status = Status::Running;
                    true
                } else {
                    state.status = Status::Parked;
                    false
                }
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Demand> {
        // A poisoned lock means a transition panicked mid-flight; the demand it guarded is still the
        // least-wrong answer, and crashing the vsync would lose the window anyway.
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // (name, runs, expected): drive one demand through `runs` of (event, posted-or-continued).
    #[test]
    fn frame_demand_transitions() {
        #[derive(Clone, Copy)]
        enum Event {
            Resume,
            Stop,
            Wake,
            Begin,
            Present,
            FinishIdle,
            FinishBusy,
        }
        use Event::*;

        #[rustfmt::skip]
        let rows: [(&str, &[Event], &[bool]); 11] = [
            ("stopped wakes nothing", &[Wake], &[false]),
            ("idle tick parks", &[Resume, Begin, FinishIdle], &[true, false]),
            ("presenting tick keeps posting", &[Resume, Begin, Present, FinishIdle], &[true, true]),
            ("wake during tick keeps posting", &[Resume, Begin, Wake, FinishIdle], &[true, false, true]),
            ("wake before tick was served by it", &[Resume, Wake, Begin, FinishIdle], &[true, false, false]),
            ("parked wakes once", &[Resume, Begin, FinishIdle, Wake, Wake], &[true, false, true, false]),
            ("resume while running posts nothing twice", &[Resume, Resume], &[true, false]),
            ("resume from parked posts", &[Resume, Begin, FinishIdle, Resume], &[true, false, true]),
            ("stop forgets the tick", &[Resume, Begin, Present, Stop, FinishIdle], &[true, false]),
            ("busy finish after stop stays stopped", &[Resume, Stop, Begin, FinishBusy], &[true, false]),
            ("recovering surface never parks", &[Resume, Begin, FinishBusy], &[true, true]),
        ];
        for (name, events, expected) in rows {
            let demand = FrameDemand::default();
            let mut posted = Vec::new();
            for event in events {
                match event {
                    Resume => posted.push(demand.resume()),
                    Wake => posted.push(demand.wake()),
                    Stop => demand.stop(),
                    Begin => demand.begin_frame(),
                    Present => demand.presented(),
                    FinishIdle => posted.push(demand.finish_frame(false)),
                    FinishBusy => posted.push(demand.finish_frame(true)),
                }
            }
            assert_eq!(posted, expected, "{name}");
        }
    }
}
