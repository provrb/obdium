use super::session::{Observation, Permit, Ticket};
use crate::scalar::{Scalar, Unit};
use std::io;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub struct Completion {
    pub ticket: Ticket,
    pub sample: Observation,
}

/// One worker, one queued command and one queued completion.
/// Only synthetic observations are permitted in this experiment.
pub struct DemoWorker {
    commands: SyncSender<Permit>,
    completions: Receiver<Completion>,
}

impl DemoWorker {
    pub fn spawn() -> io::Result<(Self, JoinHandle<()>)> {
        let (commands, requests) = mpsc::sync_channel::<Permit>(1);
        let (replies, completions) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("obdium-synthetic-demo".into())
            .spawn(move || {
                let mut source = SyntheticSource;
                while let Ok(permit) = requests.recv() {
                    let Some(sample) = observe(&mut source, &permit, Instant::now) else {
                        continue;
                    };
                    let reply = Completion {
                        ticket: permit.ticket(),
                        sample,
                    };
                    if publish(&replies, &permit, reply, Instant::now, thread::sleep)
                        == Publication::Disconnected
                    {
                        break;
                    }
                }
            })?;
        Ok((
            Self {
                commands,
                completions,
            },
            thread,
        ))
    }

    pub fn submit(&self, permit: Permit) -> Result<(), TrySendError<Permit>> {
        self.commands.try_send(permit)
    }

    pub fn receive(&self) -> Result<Completion, TryRecvError> {
        self.completions.try_recv()
    }
}

// Backpressure must not extend the observation deadline or block cancellation.
const PUBLICATION_RETRY_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Debug, PartialEq, Eq)]
enum Publication {
    Sent,
    ExpiredOrCancelled,
    Disconnected,
}

fn publish(
    replies: &SyncSender<Completion>,
    permit: &Permit,
    mut reply: Completion,
    mut now: impl FnMut() -> Instant,
    mut wait: impl FnMut(Duration),
) -> Publication {
    loop {
        if !permit.is_live(now()) {
            return Publication::ExpiredOrCancelled;
        }
        match replies.try_send(reply) {
            Ok(()) => return Publication::Sent,
            Err(TrySendError::Disconnected(_)) => return Publication::Disconnected,
            Err(TrySendError::Full(pending)) => {
                reply = pending;
                let Some(remaining) = permit.remaining(now()) else {
                    return Publication::ExpiredOrCancelled;
                };
                wait(remaining.min(PUBLICATION_RETRY_INTERVAL));
            }
        }
    }
}

/// Read-only observation boundary, owned by the worker thread.
/// Production transport is deliberately not implemented here. A future
/// source must bound its first I/O by the supplied budget, refresh the
/// permit before subsequent operations and never extend the deadline.
trait ObservationSource {
    fn read_engine_speed(&mut self, permit: &Permit, budget: Duration) -> io::Result<Scalar>;
}

struct SyntheticSource;

impl ObservationSource for SyntheticSource {
    fn read_engine_speed(&mut self, _permit: &Permit, _budget: Duration) -> io::Result<Scalar> {
        Ok(Scalar::new(1726.0, Unit::RPM, None))
    }
}

fn observe(
    source: &mut impl ObservationSource,
    permit: &Permit,
    mut now: impl FnMut() -> Instant,
) -> Option<Observation> {
    if !permit.claim(now()) {
        return None;
    }
    // Claiming a permit does not freeze time. Refresh the remaining budget
    // immediately before dispatching the first transport operation.
    let budget = permit.remaining(now())?;
    let outcome = match source.read_engine_speed(permit, budget) {
        Ok(sample) => Observation::from_scalar(&sample),
        Err(error) => match error.kind() {
            io::ErrorKind::TimedOut => Observation::SourceTimeout,
            io::ErrorKind::NotConnected
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::BrokenPipe => Observation::SourceDisconnected,
            io::ErrorKind::Unsupported => Observation::Unsupported,
            io::ErrorKind::InvalidData => Observation::Invalid,
            _ => Observation::SourceFailure,
        },
    };
    // Sample the clock again after the source returns; its work may have
    // consumed the remaining budget even if the initial claim succeeded.
    permit.is_live(now()).then_some(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview_services::session::PreviewSession;
    use std::cell::Cell;

    #[test]
    fn worker_returns_correlated_synthetic_sample_and_shuts_down() {
        let (worker, thread) = DemoWorker::spawn().expect("worker");
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(Instant::now()).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        worker.submit(permit).expect("submit");
        let reply = worker
            .completions
            .recv_timeout(Duration::from_secs(10))
            .expect("reply");
        assert_eq!(reply.ticket, ticket);
        assert_eq!(reply.sample, Observation::Rpm(1726.0));
        drop(worker);
        thread.join().expect("shutdown");
    }

    #[test]
    fn full_queue_and_closed_channels_are_explicit_and_nonblocking() {
        let (commands, requests) = mpsc::sync_channel(1);
        let (replies, completions) = mpsc::sync_channel(1);
        let worker = DemoWorker {
            commands,
            completions,
        };
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(Instant::now()).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        assert!(worker.submit(permit.clone()).is_ok());
        assert!(matches!(
            worker.submit(permit.clone()),
            Err(TrySendError::Full(_))
        ));
        assert!(matches!(worker.receive(), Err(TryRecvError::Empty)));
        drop(requests);
        drop(replies);
        assert!(matches!(
            worker.submit(permit),
            Err(TrySendError::Disconnected(_))
        ));
        assert!(matches!(worker.receive(), Err(TryRecvError::Disconnected)));
    }

    #[test]
    fn shutdown_releases_worker_even_with_unconsumed_replies() {
        let (worker, thread) = DemoWorker::spawn().expect("worker");
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(Instant::now()).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        worker.submit(permit).expect("first submit");
        // Wait for the first result, then leave a distinct reply unconsumed.
        let reply = worker
            .completions
            .recv_timeout(Duration::from_secs(10))
            .expect("first reply");
        assert!(session.complete(reply.ticket, reply.sample, Instant::now()));
        let next = session.request(Instant::now()).expect("next ticket");
        let permit = session.permit(next).expect("next permit");
        worker.submit(permit).expect("second submit");
        drop(worker);
        thread.join().expect("shutdown");
    }

    #[test]
    fn full_reply_queue_cannot_extend_request_deadline() {
        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let (replies, receiver) = mpsc::sync_channel(1);
        replies
            .send(Completion {
                ticket,
                sample: Observation::NoData,
            })
            .expect("fill queue");
        let clock = Cell::new(now + Duration::from_millis(1995));
        let waits = Cell::new(0);
        assert_eq!(
            publish(
                &replies,
                &permit,
                Completion {
                    ticket,
                    sample: Observation::Rpm(1726.0),
                },
                || clock.get(),
                |delay| {
                    assert_eq!(delay, Duration::from_millis(5));
                    waits.set(waits.get() + 1);
                    clock.set(clock.get() + delay);
                },
            ),
            Publication::ExpiredOrCancelled
        );
        assert_eq!(waits.get(), 1);
        assert_eq!(
            receiver.try_recv().expect("queued reply").sample,
            Observation::NoData
        );
        assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
    }

    #[test]
    fn publication_recovers_when_queue_drains_without_repeating_observation() {
        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let (replies, receiver) = mpsc::sync_channel(1);
        replies
            .send(Completion {
                ticket,
                sample: Observation::NoData,
            })
            .expect("fill queue");
        let waits = Cell::new(0);
        assert_eq!(
            publish(
                &replies,
                &permit,
                Completion {
                    ticket,
                    sample: Observation::Rpm(1726.0),
                },
                || now,
                |delay| {
                    assert_eq!(delay, PUBLICATION_RETRY_INTERVAL);
                    waits.set(waits.get() + 1);
                    assert_eq!(
                        receiver.try_recv().expect("old reply").sample,
                        Observation::NoData
                    );
                },
            ),
            Publication::Sent
        );
        assert_eq!(waits.get(), 1);
        let reply = receiver.try_recv().expect("new reply");
        assert_eq!(reply.ticket, ticket);
        assert_eq!(reply.sample, Observation::Rpm(1726.0));
    }

    #[test]
    fn cancellation_and_receiver_loss_stop_publication() {
        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let (replies, receiver) = mpsc::sync_channel(1);
        replies
            .send(Completion {
                ticket,
                sample: Observation::NoData,
            })
            .expect("fill queue");
        assert_eq!(
            publish(
                &replies,
                &permit,
                Completion {
                    ticket,
                    sample: Observation::Rpm(1726.0),
                },
                || now,
                |_| session.stop(),
            ),
            Publication::ExpiredOrCancelled
        );
        assert_eq!(
            receiver.try_recv().expect("old reply").sample,
            Observation::NoData
        );
        assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
        assert!(session.start());
        let ticket = session.request(now).expect("new ticket");
        let permit = session.permit(ticket).expect("new permit");
        drop(receiver);
        assert_eq!(
            publish(
                &replies,
                &permit,
                Completion {
                    ticket,
                    sample: Observation::Rpm(1726.0),
                },
                || now,
                |_| panic!("closed receiver must not wait"),
            ),
            Publication::Disconnected
        );
    }

    #[test]
    fn revoked_and_expired_permits_are_not_processed() {
        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let mut source = SyntheticSource;
        assert!(observe(&mut source, &permit, || now + Duration::from_secs(2)).is_none());
        session.stop();
        assert!(observe(&mut source, &permit, || now).is_none());
    }

    #[test]
    fn observation_boundary_reads_only_once_and_preserves_missing_data() {
        #[derive(Default)]
        struct MissingSource {
            reads: usize,
        }

        impl ObservationSource for MissingSource {
            fn read_engine_speed(
                &mut self,
                _permit: &Permit,
                _budget: Duration,
            ) -> io::Result<Scalar> {
                self.reads += 1;
                Ok(Scalar::no_data())
            }
        }

        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let mut source = MissingSource::default();
        let sample = observe(&mut source, &permit, || now).expect("observation");
        assert!(session.complete(ticket, sample, now));
        assert_eq!(session.rpm_text(), "No data");
        assert!(observe(&mut source, &permit, || now).is_none());
        assert_eq!(source.reads, 1);
    }

    #[test]
    fn source_error_is_delivered_once_without_inventing_measurement() {
        struct FailedSource;

        impl ObservationSource for FailedSource {
            fn read_engine_speed(
                &mut self,
                _permit: &Permit,
                _budget: Duration,
            ) -> io::Result<Scalar> {
                Err(io::Error::other("synthetic failure"))
            }
        }

        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let mut source = FailedSource;
        let outcome = observe(&mut source, &permit, || now).expect("outcome");
        assert_eq!(outcome, Observation::SourceFailure);
        assert!(session.complete(ticket, outcome, now));
        assert_eq!(session.rpm_text(), "Source read failed");
        assert!(observe(&mut source, &permit, || now).is_none());
    }

    #[test]
    fn source_error_kinds_remain_distinct_and_do_not_retry() {
        struct FailedSource(io::ErrorKind);

        impl ObservationSource for FailedSource {
            fn read_engine_speed(
                &mut self,
                _permit: &Permit,
                _budget: Duration,
            ) -> io::Result<Scalar> {
                Err(self.0.into())
            }
        }

        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        for (kind, expected) in [
            (io::ErrorKind::TimedOut, Observation::SourceTimeout),
            (io::ErrorKind::NotConnected, Observation::SourceDisconnected),
            (
                io::ErrorKind::ConnectionReset,
                Observation::SourceDisconnected,
            ),
            (io::ErrorKind::Unsupported, Observation::Unsupported),
            (io::ErrorKind::InvalidData, Observation::Invalid),
            (io::ErrorKind::WouldBlock, Observation::SourceFailure),
        ] {
            let ticket = session.request(now).expect("ticket");
            let permit = session.permit(ticket).expect("permit");
            let mut source = FailedSource(kind);
            let outcome = observe(&mut source, &permit, || now).expect("outcome");
            assert_eq!(outcome, expected);
            assert!(session.complete(ticket, outcome, now));
            assert!(observe(&mut source, &permit, || now).is_none());
        }
    }

    #[test]
    fn cancellation_inside_source_suppresses_result() {
        struct CancelledSource<'a>(&'a mut PreviewSession);

        impl ObservationSource for CancelledSource<'_> {
            fn read_engine_speed(
                &mut self,
                _permit: &Permit,
                _budget: Duration,
            ) -> io::Result<Scalar> {
                self.0.stop();
                Ok(Scalar::new(1726.0, Unit::RPM, None))
            }
        }

        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let mut source = CancelledSource(&mut session);
        assert!(observe(&mut source, &permit, || now).is_none());
        assert!(!session.is_active());
        assert_eq!(session.rpm_text(), "Unavailable");
    }

    #[test]
    fn observation_crossing_deadline_is_discarded_without_retry() {
        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let deadline = now + Duration::from_secs(2);
        let mut clock = [now, now, deadline].into_iter();
        let mut source = SyntheticSource;
        assert!(observe(&mut source, &permit, || {
            clock.next().expect("clock sample")
        })
        .is_none());
        assert!(clock.next().is_none());
        assert!(observe(&mut source, &permit, || now).is_none());
        assert!(session.expire(deadline));
        assert_eq!(session.rpm_text(), "Timed out");
    }

    // Deterministic fake transport: its configured read cost cannot consume
    // more than the caller's remaining budget. No wall-clock sleeps or I/O.
    struct TimedSource<'a> {
        clock: &'a Cell<Instant>,
        cost: Duration,
        budgets: Vec<Duration>,
    }

    impl ObservationSource for TimedSource<'_> {
        fn read_engine_speed(&mut self, _permit: &Permit, budget: Duration) -> io::Result<Scalar> {
            self.budgets.push(budget);
            self.clock.set(self.clock.get() + self.cost.min(budget));
            if self.cost >= budget {
                Err(io::ErrorKind::TimedOut.into())
            } else {
                Ok(Scalar::new(1726.0, Unit::RPM, None))
            }
        }
    }

    #[test]
    fn transport_receives_remaining_budget_not_original_timeout() {
        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let clock = Cell::new(now + Duration::from_millis(750));
        let mut source = TimedSource {
            clock: &clock,
            cost: Duration::from_millis(250),
            budgets: Vec::new(),
        };
        let sample = observe(&mut source, &permit, || clock.get()).expect("sample");
        assert_eq!(source.budgets, [Duration::from_millis(1250)]);
        assert_eq!(clock.get(), now + Duration::from_secs(1));
        assert!(session.complete(ticket, sample, clock.get()));
        assert_eq!(session.rpm_text(), "1726 rpm (synthetic)");
    }

    #[test]
    fn deadline_between_claim_and_dispatch_prevents_transport_read() {
        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let deadline = now + Duration::from_secs(2);
        let clock = Cell::new(now);
        let mut source = TimedSource {
            clock: &clock,
            cost: Duration::ZERO,
            budgets: Vec::new(),
        };
        let mut times = [now, deadline].into_iter();
        assert!(observe(&mut source, &permit, || {
            times.next().expect("clock sample")
        })
        .is_none());
        assert!(source.budgets.is_empty());
        assert!(session.expire(deadline));
        assert_eq!(session.rpm_text(), "Timed out");
    }

    #[test]
    fn over_budget_transport_stops_at_deadline_without_retry() {
        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        let ticket = session.request(now).expect("ticket");
        let permit = session.permit(ticket).expect("permit");
        let clock = Cell::new(now + Duration::from_millis(1500));
        let mut source = TimedSource {
            clock: &clock,
            cost: Duration::from_secs(5),
            budgets: Vec::new(),
        };
        assert!(observe(&mut source, &permit, || clock.get()).is_none());
        assert_eq!(clock.get(), now + Duration::from_secs(2));
        assert!(session.expire(clock.get()));
        assert_eq!(session.rpm_text(), "Timed out");
        assert!(observe(&mut source, &permit, || clock.get()).is_none());
        assert_eq!(source.budgets, [Duration::from_millis(500)]);
    }

    #[test]
    fn standard_rpm_source_rejects_values_outside_pid_range() {
        struct RpmSource(f32);

        impl ObservationSource for RpmSource {
            fn read_engine_speed(
                &mut self,
                _permit: &Permit,
                _budget: Duration,
            ) -> io::Result<Scalar> {
                Ok(Scalar::new(self.0, Unit::RPM, None))
            }
        }

        let now = Instant::now();
        let mut session = PreviewSession::default();
        assert!(session.start());
        for (value, expected) in [
            (0.0, Observation::Rpm(0.0)),
            (16383.75, Observation::Rpm(16383.75)),
            (16384.0, Observation::Invalid),
            (f32::MAX, Observation::Invalid),
            (-0.25, Observation::Invalid),
            (f32::NAN, Observation::Invalid),
            (f32::INFINITY, Observation::Invalid),
        ] {
            let ticket = session.request(now).expect("ticket");
            let permit = session.permit(ticket).expect("permit");
            let mut source = RpmSource(value);
            let sample = observe(&mut source, &permit, || now).expect("observation");
            assert_eq!(sample, expected);
            assert!(session.complete(ticket, sample, now));
            assert_eq!(session.rpm_text(), expected.text());
        }
    }
}
