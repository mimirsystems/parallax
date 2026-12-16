// Ported from software-mansion/react-native-reanimated packages/react-native-reanimated/src/animation/sequence.ts
// (`withSequence`) and src/animation/delay.ts (`withDelay`) @ 4.8.0 (9262dae6a2f9ac39aab74f31dc83ce1d4363292a).
// Copyright (c) 2016 Software Mansion. MIT, see third_party/reanimated/LICENSE.
//
// A layout transition runs one sequence per component (Reanimated animates `originX`, `originY`, `width`, `height`,
// `opacity` each with its own `withSequence(withDelay(..))`). Kept: each step starts from where the one before
// stopped, with its velocity (`nextAnim.onStart(nextAnim, currentAnim.current, now, currentAnim)`), a delay holds the
// value. Changed: a step starts the moment the step before ends (a timed step's end is exact), where Reanimated starts
// it on the frame after. Dropped: per-step callbacks and per-step `reduceMotion` (a motion has one setting).

use std::{collections::VecDeque, time::Duration};

use crate::motion::{Components, Driver, Frame, MAX_COMPONENTS, MotionValue, Transition};

/// One step of a component's sequence.
#[derive(Clone)]
pub enum Step {
    /// Hold the value for a while (Reanimated's `withDelay`).
    Hold(Duration),
    /// Go to a value by a timed or spring transition (`withTiming`, `withSpring`).
    To(f32, Transition),
}

/// A step under way, with the time (since the sequence started) it started at.
enum Running {
    /// Holding until `until`.
    Hold { until: Duration },
    /// Driven; a timed step ends at `ends`, a spring when it settles.
    Driven {
        driver: Box<dyn Driver<f32>>,
        started: Duration,
        ends: Option<Duration>,
    },
}

/// One component's sequence.
struct Channel {
    steps: VecDeque<Step>,
    running: Option<Running>,
    /// When the step before ended (the next step's start).
    ended: Duration,
    value: f32,
    velocity: f32,
}

impl Channel {
    fn new(value: f32, velocity: f32, steps: Vec<Step>) -> Self {
        Channel {
            steps: steps.into(),
            running: None,
            ended: Duration::ZERO,
            value,
            velocity,
        }
    }

    /// Advances to `elapsed`; returns whether this channel is done.
    fn advance(&mut self, elapsed: Duration) -> bool {
        loop {
            let Some(running) = &mut self.running else {
                let Some(step) = self.steps.pop_front() else {
                    self.velocity = 0.;
                    return true;
                };
                self.running = Some(match step {
                    Step::Hold(hold) => Running::Hold {
                        until: self.ended + hold,
                    },
                    Step::To(target, transition) => Running::Driven {
                        ends: match &transition {
                            Transition::Timing(timing) => Some(self.ended + timing.duration),
                            Transition::Spring(_) => None,
                        },
                        driver: transition.driver(self.value, self.velocity, target),
                        started: self.ended,
                    },
                });
                continue;
            };
            match running {
                Running::Hold { until } => {
                    self.velocity = 0.;
                    if elapsed < *until {
                        return false;
                    }
                    self.ended = *until;
                }
                Running::Driven {
                    driver,
                    started,
                    ends,
                } => {
                    let frame = driver.frame(elapsed.saturating_sub(*started));
                    (self.value, self.velocity) = (frame.value, frame.velocity);
                    if !frame.done {
                        return false;
                    }
                    self.ended = ends.unwrap_or(elapsed);
                }
            }
            self.running = None;
        }
    }

    /// Where the sequence ends: its last target, or where it is if it has none.
    fn end(&self) -> f32 {
        let last = self.steps.iter().rev().find_map(|step| match step {
            Step::To(target, _) => Some(*target),
            Step::Hold(_) => None,
        });
        last.unwrap_or(match &self.running {
            Some(Running::Driven { driver, .. }) => driver.reduced(&self.value),
            Some(Running::Hold { .. }) | None => self.value,
        })
    }
}

/// Runs one sequence of [`Step`]s per component of `T`, all started together (Reanimated's layout animation values:
/// one `withSequence` per key). Done when every component is.
pub struct Steps<T> {
    channels: Vec<Channel>,
    _value: std::marker::PhantomData<T>,
}

impl<T: MotionValue> Steps<T> {
    /// Sequences from `value` moving at `velocity`, one per component of `T` (missing ones hold still).
    pub fn new(value: T, velocity: T, mut steps: Vec<Vec<Step>>) -> Self {
        // `resize` only grows: more vecs than components would index past the
        // components array (panic) or run phantom channels nobody reads.
        steps.truncate(T::COMPONENTS);
        steps.resize(T::COMPONENTS, Vec::new());
        let (value, velocity) = (value.to_components(), velocity.to_components());
        let channels = steps
            .into_iter()
            .enumerate()
            .map(|(i, steps)| Channel::new(value[i], velocity[i], steps))
            .collect();
        Steps {
            channels,
            _value: std::marker::PhantomData,
        }
    }

    fn collect(&self, component: impl Fn(&Channel) -> f32) -> T {
        let mut components: Components = [0.; MAX_COMPONENTS];
        for (slot, channel) in components.iter_mut().zip(&self.channels) {
            *slot = component(channel);
        }
        T::from_components(components)
    }
}

impl<T: MotionValue> Driver<T> for Steps<T> {
    fn frame(&mut self, elapsed: Duration) -> Frame<T> {
        let mut done = true;
        for channel in &mut self.channels {
            done &= channel.advance(elapsed);
        }
        Frame {
            value: self.collect(|channel| channel.value),
            velocity: self.collect(|channel| channel.velocity),
            done,
        }
    }

    fn reduced(&self, _current: &T) -> T {
        self.collect(Channel::end)
    }
}
