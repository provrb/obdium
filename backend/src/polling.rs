//! Decides which reading to ask the car for next.
//!
//! An adapter answers one request at a time, and a cheap one manages about
//! four a second. So there is one queue, not a timer per reading: whatever is
//! most overdue for its own pace goes next. With a fast adapter every reading
//! keeps its pace. With a slow one they all slow down together, and none is
//! starved.
//!
//! No threads, clock or serial port in here, so it can be tested.

use std::{
    collections::HashMap,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

/// Keeps background polling off the adapter for as long as it exists.
pub struct PausePolling(());

impl PausePolling {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        crate::PAUSE_OBD_COUNT.fetch_add(1, Ordering::Relaxed);
        Self(())
    }
}

impl Drop for PausePolling {
    fn drop(&mut self) {
        crate::PAUSE_OBD_COUNT.fetch_sub(1, Ordering::Relaxed);
    }
}

/// How fast a reading changes, and so how often it is worth asking for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Engine speed, vehicle speed, throttle
    Fast,
    Normal,
    /// Temperatures
    Slow,
    /// Fuel level, odometer
    Rare,
}

/// Where a reading is wanted, the least pressing first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// Only in the recording being made
    Recording,
    /// A card in the long Live data list
    List,
    /// On an open Space or graph
    Focus,
}

impl Pace {
    fn period(self, place: Place) -> Duration {
        use Place::*;
        Duration::from_millis(match (self, place) {
            (Pace::Fast, Focus) => 250,
            (Pace::Fast, List) => 500,
            (Pace::Fast, Recording) => 2000,
            (Pace::Normal, Focus) => 1000,
            (Pace::Normal, List) => 3000,
            (Pace::Normal, Recording) => 5000,
            (Pace::Slow, Focus) => 2000,
            (Pace::Slow, List | Recording) => 5000,
            (Pace::Rare, Focus) => 5000,
            (Pace::Rare, List | Recording) => 30_000,
        })
    }

    /// When the adapter can't keep up, fast readings give up less.
    fn weight(self) -> f64 {
        if self == Pace::Fast {
            2.0
        } else {
            1.0
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub id: String,
    pub pace: Pace,
    pub place: Place,
}

struct Task {
    wanted: Option<(Pace, Place)>,
    since: Instant,
    last: Option<Instant>,
    order: usize,
    /// Requests in a row without an answer
    misses: u32,
    ever_answered: bool,
}

impl Task {
    fn period(&self) -> Option<Duration> {
        let (pace, place) = self.wanted?;
        // One missed answer is normal. After that, ask less and less often.
        let longest = Duration::from_secs(if self.ever_answered { 10 } else { 60 });
        let period = pace.period(place);
        let backed_off = period * 2u32.pow(self.misses.saturating_sub(1).min(8));
        Some(backed_off.min(longest.max(period)))
    }

    /// Periods since it was last asked for. 1 or more is due.
    fn overdue(&self, now: Instant) -> Option<f64> {
        let period = self.period()?.as_secs_f64();
        Some(match self.last {
            Some(last) => now.saturating_duration_since(last).as_secs_f64() / period,
            // Never asked for: due at once, and more so each second whatever
            // its pace, so a new page fills in before it settles down.
            None => 1.0 + now.saturating_duration_since(self.since).as_secs_f64(),
        })
    }
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Ask(String),
    /// Nothing is due for this long
    Wait(Duration),
    Nothing,
}

#[derive(Default)]
pub struct Scheduler {
    tasks: HashMap<String, Task>,
}

impl Scheduler {
    /// Replaces what is wanted. A reading wanted twice is asked for once. One
    /// that comes back keeps its history, so a reading the car never answers
    /// isn't tried eagerly every time a page opens.
    pub fn want(&mut self, wanted: &[Wanted], now: Instant) {
        for task in self.tasks.values_mut() {
            task.wanted = None;
        }
        for (order, want) in wanted.iter().enumerate() {
            let task = self.tasks.entry(want.id.clone()).or_insert(Task {
                wanted: None,
                since: now,
                last: None,
                order,
                misses: 0,
                ever_answered: false,
            });
            match &mut task.wanted {
                Some((_, place)) => *place = want.place.max(*place),
                empty => {
                    *empty = Some((want.pace, want.place));
                    task.order = order;
                }
            }
        }
    }

    pub fn next(&self, now: Instant) -> Next {
        let mut best: Option<(f64, usize, &str)> = None;
        let mut soonest: Option<Duration> = None;
        for (id, task) in &self.tasks {
            let (Some(overdue), Some(period), Some((pace, _))) =
                (task.overdue(now), task.period(), task.wanted)
            else {
                continue;
            };
            if overdue < 1.0 {
                let left = period.mul_f64(1.0 - overdue);
                soonest = Some(soonest.map_or(left, |s| s.min(left)));
                continue;
            }
            let score = overdue * pace.weight();
            if best.is_none_or(|(s, order, _)| score > s || (score == s && task.order < order)) {
                best = Some((score, task.order, id));
            }
        }
        match (best, soonest) {
            (Some((_, _, id)), _) => Next::Ask(id.to_string()),
            (None, Some(wait)) => Next::Wait(wait),
            (None, None) => Next::Nothing,
        }
    }

    /// `started` is when the request was sent, so a slow answer doesn't
    /// stretch the pace.
    pub fn done(&mut self, id: &str, started: Instant, answered: bool) {
        if let Some(task) = self.tasks.get_mut(id) {
            task.last = Some(started);
            task.misses = if answered { 0 } else { task.misses + 1 };
            task.ever_answered |= answered;
        }
    }

    /// Starts every reading afresh: the car is back after going quiet, so old
    /// answers and old misses say nothing.
    pub fn restart(&mut self, now: Instant) {
        for task in self.tasks.values_mut() {
            task.misses = 0;
            task.last = None;
            task.since = now;
        }
    }
}

/// Which service 01 PIDs the car says it has. A range it didn't answer for
/// stays unknown, and unknown PIDs are still tried.
#[derive(Clone, Debug)]
pub struct SupportedPids([Option<bool>; 256]);

impl Default for SupportedPids {
    fn default() -> Self {
        Self([None; 256])
    }
}

impl SupportedPids {
    /// Records one `01<base>` reply, the bits of every ECU combined.
    pub fn record(&mut self, base: u8, bits: u32) {
        for i in 0..32u8 {
            if let Some(pid) = base.checked_add(i + 1) {
                self.0[pid as usize] = Some(bits & (1 << (31 - i)) != 0);
            }
        }
    }

    /// The car has nothing above `base`.
    pub fn none_after(&mut self, base: u8) {
        self.0[base as usize + 1..].fill(Some(false));
    }

    /// What the car said about a PID. None if it didn't say.
    pub fn reported(&self, pid: u8) -> Option<bool> {
        self.0[pid as usize]
    }

    pub fn worth_asking(&self, pid: u8) -> bool {
        self.0[pid as usize] != Some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::Place::{Focus, List, Recording};
    use super::*;

    fn want(id: &str, pace: Pace, place: Place) -> Wanted {
        Wanted {
            id: id.into(),
            pace,
            place,
        }
    }

    /// Runs the queue against an adapter that takes `latency` per request, on
    /// a pretend clock. Returns how often each reading was asked for.
    fn run(
        scheduler: &mut Scheduler,
        latency: Duration,
        length: Duration,
        answers: impl Fn(&str) -> bool,
    ) -> HashMap<String, usize> {
        let start = Instant::now();
        let mut now = start;
        let mut asked = HashMap::new();
        while now < start + length {
            match scheduler.next(now) {
                Next::Ask(id) => {
                    scheduler.done(&id, now, answers(&id));
                    *asked.entry(id).or_default() += 1;
                    now += latency;
                }
                Next::Wait(wait) => now += wait.max(Duration::from_millis(1)),
                Next::Nothing => break,
            }
        }
        asked
    }

    fn wait(scheduler: &Scheduler, now: Instant) -> u128 {
        match scheduler.next(now) {
            Next::Wait(wait) => wait.as_millis(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_shared_reading_is_asked_for_once() {
        let mut scheduler = Scheduler::default();
        let now = Instant::now();
        scheduler.want(
            &[
                want("rpm", Pace::Fast, List),
                want("rpm", Pace::Fast, Focus),
            ],
            now,
        );
        assert_eq!(scheduler.next(now), Next::Ask("rpm".into()));
        scheduler.done("rpm", now, true);
        // The faster of the two paces wins.
        assert!(wait(&scheduler, now) <= 250);
    }

    #[test]
    fn a_fast_adapter_keeps_every_pace() {
        let mut scheduler = Scheduler::default();
        scheduler.want(
            &[
                want("rpm", Pace::Fast, Focus),
                want("load", Pace::Normal, Focus),
                want("coolant", Pace::Slow, Focus),
            ],
            Instant::now(),
        );
        let asked = run(
            &mut scheduler,
            Duration::from_millis(20),
            Duration::from_secs(20),
            |_| true,
        );
        assert!((72..=81).contains(&asked["rpm"]), "{asked:?}");
        assert!((18..=21).contains(&asked["load"]), "{asked:?}");
        assert!((9..=11).contains(&asked["coolant"]), "{asked:?}");
    }

    #[test]
    fn a_slow_adapter_starves_nothing() {
        let mut scheduler = Scheduler::default();
        let mut wanted = vec![
            want("rpm", Pace::Fast, Focus),
            want("speed", Pace::Fast, Focus),
        ];
        wanted.extend((0..20).map(|i| want(&format!("n{i}"), Pace::Normal, List)));
        wanted.extend((0..10).map(|i| want(&format!("s{i}"), Pace::Slow, List)));
        wanted.push(want("odometer", Pace::Rare, List));
        scheduler.want(&wanted, Instant::now());
        // Everything has been tried once within seconds.
        let first = run(
            &mut scheduler,
            Duration::from_millis(250),
            Duration::from_secs(20),
            |_| true,
        );
        assert_eq!(first.len(), wanted.len(), "{first:?}");
        let asked = run(
            &mut scheduler,
            Duration::from_millis(250),
            Duration::from_secs(60),
            |_| true,
        );
        assert!(asked["s0"] >= 2, "{asked:?}");
        // Still the freshest reading on the screen, by a wide margin.
        assert!(asked["rpm"] >= 5 * asked["n0"], "{asked:?}");
    }

    #[test]
    fn a_reading_without_an_answer_is_asked_for_less() {
        let mut scheduler = Scheduler::default();
        scheduler.want(
            &[
                want("dead", Pace::Normal, Focus),
                want("live", Pace::Normal, Focus),
            ],
            Instant::now(),
        );
        let asked = run(
            &mut scheduler,
            Duration::from_millis(50),
            Duration::from_secs(120),
            |id| id == "live",
        );
        assert!(asked["live"] > 105, "{asked:?}");
        assert!(asked["dead"] <= 8, "{asked:?}");
    }

    #[test]
    fn one_missed_answer_changes_nothing_and_recovery_is_quick() {
        let mut scheduler = Scheduler::default();
        let now = Instant::now();
        scheduler.want(&[want("x", Pace::Normal, Focus)], now);
        scheduler.done("x", now, true);
        scheduler.done("x", now, false);
        assert!(wait(&scheduler, now) <= 1000);
        for _ in 0..20 {
            scheduler.done("x", now, false);
        }
        // It did answer once, so it is never left for a whole minute.
        assert!((9_000..=10_000).contains(&wait(&scheduler, now)));
        scheduler.done("x", now, true);
        assert!(wait(&scheduler, now) <= 1000);
    }

    /// A 2013 Golf on a Bluetooth adapter that takes 180 ms, with four
    /// readings on screen while everything is recorded.
    #[test]
    fn recording_everything_leaves_the_screen_ahead() {
        let mut scheduler = Scheduler::default();
        let mut wanted: Vec<_> = (0..4).map(|i| want(&format!("screen{i}"), Pace::Normal, Focus)).collect();
        wanted.extend((0..3).map(|i| want(&format!("fast{i}"), Pace::Fast, Recording)));
        wanted.extend((0..13).map(|i| want(&format!("n{i}"), Pace::Normal, Recording)));
        wanted.extend((0..5).map(|i| want(&format!("s{i}"), Pace::Slow, Recording)));
        scheduler.want(&wanted, Instant::now());
        let minutes = Duration::from_secs(300);
        let asked = run(&mut scheduler, Duration::from_millis(180), minutes, |_| true);
        // Every 2.5 s or better, so a widget never says its value is old.
        assert!(asked["screen0"] >= 120, "{asked:?}");
        assert!(asked["fast0"] >= 120, "{asked:?}");
        assert!(asked["n12"] >= 24 && asked["s4"] >= 24, "{asked:?}");
    }

    #[test]
    fn nothing_wanted_means_nothing_asked() {
        let mut scheduler = Scheduler::default();
        let now = Instant::now();
        assert_eq!(scheduler.next(now), Next::Nothing);
        scheduler.want(&[want("rpm", Pace::Fast, Focus)], now);
        scheduler.want(&[], now);
        assert_eq!(scheduler.next(now), Next::Nothing);
    }

    #[test]
    fn a_car_that_comes_back_is_asked_again_at_once() {
        let mut scheduler = Scheduler::default();
        let now = Instant::now();
        scheduler.want(&[want("odometer", Pace::Rare, List)], now);
        for _ in 0..5 {
            scheduler.done("odometer", now, false);
        }
        assert!(wait(&scheduler, now) > 20_000);
        scheduler.restart(now);
        assert_eq!(scheduler.next(now), Next::Ask("odometer".into()));
    }

    #[test]
    fn unknown_pids_are_still_worth_asking_for() {
        let mut pids = SupportedPids::default();
        assert!(pids.worth_asking(0x0C));
        pids.record(0x00, 0x0010_0000); // only PID 0C
        assert!(pids.worth_asking(0x0C) && !pids.worth_asking(0x0D));
        assert!(pids.worth_asking(0x42), "that range never answered");
        pids.none_after(0x20);
        assert!(!pids.worth_asking(0x42) && !pids.worth_asking(0xFF));
        // The last range ends at FF without overflowing.
        pids.record(0xE0, u32::MAX);
        assert!(pids.worth_asking(0xFF));
    }
}
