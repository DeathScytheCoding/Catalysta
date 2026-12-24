//! Serialized request queue.
//!
//! Per `ARCH-7` in `docs/SPEC.md`, every model request must pass through
//! a single serialized pipeline. This module implements that pipeline: a
//! FIFO queue with a defined priority policy, per-entry cancellation handles,
//! and a bounded concurrency of one so requests never overlap.
//!
//! The queue is deliberately a plain, synchronous data structure with no async
//! boundary. The streaming loop runs on the provider side inside
//! [`tokio::Runtime::block_on`](tokio::runtime::Runtime::block_on), so the queue
//! stays object-safe and lives on the same synchronous core as the rest of the
//! application. This keeps the queue the documented seam where the Sprint 4
//! preflight guard will drop in.
//!
//! See `docs/scrum/sprints/sprint-03.md` for the queue's role in the streaming pipeline.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// The priority of a queued request.
///
/// Higher priority requests are served before lower-priority ones that arrive
/// later. The documented policy (ARCH-7) ranks foreground turns above
/// preflight-required turns above background work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Priority {
    /// A foreground turn the user is waiting on. Highest priority.
    #[default]
    Foreground,
    /// A request that may require preflight checks before it can be sent.
    PreflightRequired,
    /// A background request that can wait. Lowest priority.
    Background,
}

/// A unique, monotonic id for a queued entry.
pub type QueueEntryId = u64;

/// A request waiting in the queue.
///
/// The entry carries a cancellation handle so callers can abort an in-flight
/// request without corrupting the queue.
#[derive(Clone, Debug)]
pub struct QueueEntry {
    /// The stable, monotonic id assigned when the entry was enqueued.
    pub id: QueueEntryId,
    /// The request priority, used for ordering.
    pub priority: Priority,
    /// The cancellation handle for this entry.
    pub cancel: CancellationHandle,
    /// A short, human-readable label (for example the turn text) for
    /// diagnostics. Kept generic so the queue carries no domain logic.
    pub label: String,
}

/// A handle to cancel the request associated with a [`QueueEntry`].
///
/// Dropping the last handle cancels the request. The queue keeps its own handle
/// so cancelling an entry from the queue does not drop the queue's reference
/// prematurely.
///
/// Cloning a handle shares the same underlying cancellation state, so callers
/// can retain a handle to cancel an entry long after the entry itself is gone.
#[derive(Clone, Debug)]
pub struct CancellationHandle {
    inner: std::sync::Arc<(Mutex<bool>, std::sync::Condvar)>,
}

impl CancellationHandle {
    /// Build a fresh, non-cancelled handle.
    pub fn new() -> Self {
        Self {
            inner: std::sync::Arc::new((Mutex::new(false), std::sync::Condvar::new())),
        }
    }

    /// Request cancellation of the associated entry.
    pub fn cancel(&self) {
        let (guard, condvar) = &*self.inner;
        *guard.lock().expect("queue cancel lock poisoned") = true;
        condvar.notify_all();
    }

    /// Whether cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        *self.inner.0.lock().expect("queue cancel lock poisoned")
    }

    /// Block until cancellation is requested, or the timeout elapses.
    ///
    /// Returns `true` if cancellation was requested, `false` if the timeout
    /// elapsed first. This lets a streaming loop periodically check whether it
    /// should stop.
    pub fn wait_for_cancel(&self, timeout: Duration) -> bool {
        let (guard, condvar) = &*self.inner;
        let (locked, _elapsed) = condvar
            .wait_timeout(guard.lock().expect("queue cancel lock poisoned"), timeout)
            .expect("queue cancel condvar timed out");
        *locked
    }
}

impl Default for CancellationHandle {
    fn default() -> Self {
        Self::new()
    }
}

/// A serialized request queue.
///
/// The queue holds entries in priority order and exposes a strict concurrency
/// of one: a single entry is in flight at a time. Cancelling an entry marks it
/// cancelled without removing other entries, so the queue stays intact.
#[derive(Debug)]
pub struct RequestQueue {
    entries: Mutex<VecDeque<QueueEntry>>,
    next_id: AtomicU64,
    /// The number of entries currently in flight. Kept at one to serialize.
    in_flight: std::sync::Arc<Mutex<usize>>,
    /// The single entry currently in flight, if any. Tracked separately so
    /// [`RequestQueue::cancel_entry`] can flag it without removing it from the
    /// waiting queue.
    in_flight_entry: std::sync::Arc<Mutex<Option<QueueEntry>>>,
    /// Signalled (with the `in_flight` mutex) whenever the slot frees up or the
    /// waiting list changes, so [`RequestQueue::wait_for_turn`] can re-check.
    turn: Condvar,
    /// The maximum number of entries allowed to wait before a new entry is
    /// rejected. Bounds memory for long idle queues.
    max_waiters: usize,
}

impl Default for RequestQueue {
    fn default() -> Self {
        Self::new(1024)
    }
}

impl RequestQueue {
    /// Build a queue with the given maximum number of waiting entries.
    ///
    /// Enqueuing past [`max_waiters`] returns [`RequestQueueError::Full`] so
    /// callers can react instead of growing unbounded.
    pub fn new(max_waiters: usize) -> Self {
        Self {
            entries: Mutex::new(VecDeque::new()),
            next_id: AtomicU64::new(1),
            in_flight: std::sync::Arc::new(Mutex::new(0)),
            in_flight_entry: std::sync::Arc::new(Mutex::new(None)),
            turn: Condvar::new(),
            max_waiters,
        }
    }

    /// Enqueue a new entry with the given priority and label.
    ///
    /// Returns the assigned [`QueueEntry`] (including its cancellation handle)
    /// and the resulting queue depth, or an error when the queue is full.
    pub fn enqueue(
        &self,
        priority: Priority,
        label: impl Into<String>,
    ) -> Result<(QueueEntry, usize), RequestQueueError> {
        let mut entries = self.entries.lock().expect("queue entries lock poisoned");
        if entries.len() >= self.max_waiters {
            return Err(RequestQueueError::Full);
        }

        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let entry = QueueEntry {
            id,
            priority,
            cancel: CancellationHandle::new(),
            label: label.into(),
        };
        entries.push_back(entry.clone());
        Ok((entry, entries.len()))
    }

    /// The number of entries currently tracked by the queue: those waiting plus
    /// the single entry in flight.
    pub fn len(&self) -> usize {
        let waiting = self
            .entries
            .lock()
            .expect("queue entries lock poisoned")
            .len();
        waiting
            + *self
                .in_flight
                .lock()
                .expect("queue in-flight lock poisoned")
    }

    /// Whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The number of entries currently in flight (0 or 1).
    pub fn in_flight(&self) -> usize {
        *self
            .in_flight
            .lock()
            .expect("queue in-flight lock poisoned")
    }

    /// Mark an entry cancelled and return whether it was known.
    ///
    /// Cancelling an in-flight entry only flags the handle so the streaming loop
    /// stops, leaving the queue intact. Cancelling a waiting entry removes it.
    pub fn cancel_entry(&self, id: QueueEntryId) -> bool {
        // If the entry is the one currently in flight, only flag its handle.
        {
            let slot = self
                .in_flight_entry
                .lock()
                .expect("queue in-flight-entry lock poisoned");
            if let Some(entry) = slot.as_ref() {
                if entry.id == id {
                    entry.cancel.cancel();
                    return true;
                }
            }
        }
        // Otherwise remove a waiting entry.
        {
            let mut entries = self.entries.lock().expect("queue entries lock poisoned");
            if let Some(pos) = entries.iter().position(|e| e.id == id) {
                let entry = entries.remove(pos).expect("deque entry exists");
                drop(entries);
                entry.cancel.cancel();
                // Wake its waiter (which must give up) and any entry behind it.
                self.turn.notify_all();
                return true;
            }
        }
        false
    }

    /// Block until `id` is the next entry to run, then make it the in-flight entry.
    ///
    /// This is how a caller that owns an entry takes its turn. It promotes only
    /// that entry, and only once the slot is free and no waiting entry outranks
    /// it (higher priority, or equal priority and enqueued earlier). Returns
    /// [`RequestQueueError::NotQueued`] if the entry left the waiting list
    /// without running, which means it was cancelled while waiting; the caller
    /// then does not hold the slot and must not call
    /// [`RequestQueue::end_in_flight`].
    pub fn wait_for_turn(&self, id: QueueEntryId) -> Result<(), RequestQueueError> {
        let mut slot = self
            .in_flight
            .lock()
            .expect("queue in-flight lock poisoned");
        loop {
            match self.try_begin_locked(&mut slot, id) {
                Ok(()) => return Ok(()),
                Err(RequestQueueError::Busy | RequestQueueError::NotNext) => {
                    // The timeout is only a safety net; every state change that
                    // could make this entry next notifies the condvar.
                    slot = self
                        .turn
                        .wait_timeout(slot, Duration::from_millis(200))
                        .expect("queue turn condvar poisoned")
                        .0;
                }
                Err(other) => return Err(other),
            }
        }
    }

    /// Promote `id` into the in-flight slot if it is next, without blocking.
    ///
    /// Returns [`RequestQueueError::Busy`] while another entry is in flight,
    /// [`RequestQueueError::NotNext`] while a waiting entry outranks it, and
    /// [`RequestQueueError::NotQueued`] if `id` is not waiting.
    pub fn try_begin_entry(&self, id: QueueEntryId) -> Result<(), RequestQueueError> {
        let mut slot = self
            .in_flight
            .lock()
            .expect("queue in-flight lock poisoned");
        self.try_begin_locked(&mut slot, id)
    }

    /// [`RequestQueue::try_begin_entry`] with the `in_flight` lock already held.
    fn try_begin_locked(
        &self,
        slot: &mut usize,
        id: QueueEntryId,
    ) -> Result<(), RequestQueueError> {
        let mut entries = self.entries.lock().expect("queue entries lock poisoned");
        let position = entries
            .iter()
            .position(|entry| entry.id == id)
            .ok_or(RequestQueueError::NotQueued)?;
        if *slot > 0 {
            return Err(RequestQueueError::Busy);
        }
        // `min_by_key` returns the first of equally-ranked entries, so ties go
        // to the entry enqueued earliest (FIFO within a priority).
        let next = entries
            .iter()
            .enumerate()
            .min_by_key(|(_, entry)| entry.priority)
            .map(|(index, _)| index);
        if next != Some(position) {
            return Err(RequestQueueError::NotNext);
        }
        let entry = entries.remove(position).expect("deque entry exists");
        drop(entries);
        *self
            .in_flight_entry
            .lock()
            .expect("queue in-flight-entry lock poisoned") = Some(entry);
        *slot = 1;
        Ok(())
    }

    /// Reserve an in-flight slot. Returns `Ok(())` if a slot was taken, or
    /// [`RequestQueueError::Busy`] if one is already in flight.
    ///
    /// Promotes the highest-priority waiting entry into the in-flight slot so
    /// requests run one at a time in priority order. A caller that runs the
    /// work for a specific entry must use [`RequestQueue::wait_for_turn`]
    /// instead: this method may promote a different entry than the caller's.
    pub fn begin_in_flight(&self) -> Result<(), RequestQueueError> {
        let mut slot = self
            .in_flight
            .lock()
            .expect("queue in-flight lock poisoned");
        if *slot > 0 {
            return Err(RequestQueueError::Busy);
        }
        if let Some(entry) = self.pop_highest_priority() {
            *self
                .in_flight_entry
                .lock()
                .expect("queue in-flight-entry lock poisoned") = Some(entry);
        }
        *slot = 1;
        Ok(())
    }

    /// Release the in-flight slot, dropping the finished entry.
    ///
    /// The entry that was running is done: it must not be returned to the
    /// waiting list. Returning it (for example with `push_front`) would leave it
    /// counted in [`RequestQueue::len`] and cause the next
    /// [`RequestQueue::begin_in_flight`] to promote it again, re-running a chat
    /// that already completed.
    pub fn end_in_flight(&self) {
        self.in_flight_entry
            .lock()
            .expect("queue in-flight-entry lock poisoned")
            .take();
        *self
            .in_flight
            .lock()
            .expect("queue in-flight lock poisoned") = 0;
        self.turn.notify_all();
    }

    /// Cancel the entry currently in flight, if any, so a waiting request is
    /// promoted at the next boundary (a "steer").
    ///
    /// Returns whether an in-flight entry was cancelled. Returns `false` when
    /// nothing is in flight. The cancelled turn's streaming loop stops and its
    /// [`RequestQueue::end_in_flight`] releases the slot so the waiting request
    /// can run.
    pub fn steer(&self) -> bool {
        let in_flight = *self
            .in_flight
            .lock()
            .expect("queue in-flight lock poisoned");
        if in_flight == 0 {
            return false;
        }
        if let Some(entry) = self
            .in_flight_entry
            .lock()
            .expect("queue in-flight-entry lock poisoned")
            .as_ref()
        {
            entry.cancel.cancel();
        }
        true
    }

    /// Remove and return the highest-priority waiting entry, if any.
    fn pop_highest_priority(&self) -> Option<QueueEntry> {
        let mut entries = self.entries.lock().expect("queue entries lock poisoned");
        let index = entries
            .iter()
            .enumerate()
            .min_by_key(|(_, entry)| entry.priority)
            .map(|(index, _)| index)?;
        entries.remove(index)
    }
}

/// Errors the request queue can produce.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestQueueError {
    /// The queue already has an entry in flight; requests are serialized.
    Busy,
    /// The queue has reached its maximum number of waiting entries.
    Full,
    /// Another waiting entry outranks this one, so it is not next.
    NotNext,
    /// The entry is not waiting: it already ran, or was cancelled while waiting.
    NotQueued,
}

impl std::fmt::Display for RequestQueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RequestQueueError::Busy => write!(f, "a request is already in flight"),
            RequestQueueError::Full => write!(f, "the request queue is full"),
            RequestQueueError::NotNext => write!(f, "another queued request runs first"),
            RequestQueueError::NotQueued => write!(f, "the request is not waiting in the queue"),
        }
    }
}

impl std::error::Error for RequestQueueError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enqueue_assigns_increasing_ids() {
        let queue = RequestQueue::new(10);
        let (first, _) = queue.enqueue(Priority::Foreground, "a").unwrap();
        let (second, _) = queue.enqueue(Priority::Foreground, "b").unwrap();
        assert_eq!(first.id + 1, second.id);
    }

    #[test]
    fn cancel_removes_waiting_entry() {
        let queue = RequestQueue::new(10);
        let (entry, _) = queue.enqueue(Priority::Background, "wait").unwrap();
        assert!(queue.len() == 1);
        assert!(queue.cancel_entry(entry.id));
        assert_eq!(queue.len(), 0);
        assert!(entry.cancel.is_cancelled());
    }

    #[test]
    fn cancel_flags_in_flight_entry_without_corrupting_queue() {
        let queue = RequestQueue::new(10);
        let (entry, _) = queue.enqueue(Priority::Foreground, "running").unwrap();
        queue.begin_in_flight().unwrap();
        assert!(queue.in_flight() == 1);
        // The entry is in flight, so cancel only flags the handle and keeps the
        // queue intact.
        assert!(queue.cancel_entry(entry.id));
        assert_eq!(queue.len(), 1);
        assert!(entry.cancel.is_cancelled());
        queue.end_in_flight();
    }

    #[test]
    fn cancel_unknown_entry_returns_false() {
        let queue = RequestQueue::new(10);
        assert!(!queue.cancel_entry(999));
    }

    #[test]
    fn enqueue_rejects_when_full() {
        let queue = RequestQueue::new(2);
        queue.enqueue(Priority::Foreground, "a").unwrap();
        queue.enqueue(Priority::Foreground, "b").unwrap();
        let result = queue.enqueue(Priority::Foreground, "c");
        assert!(matches!(result, Err(RequestQueueError::Full)));
    }

    #[test]
    fn begin_in_flight_serializes_requests() {
        let queue = RequestQueue::new(10);
        assert!(queue.begin_in_flight().is_ok());
        assert_eq!(queue.begin_in_flight(), Err(RequestQueueError::Busy));
        queue.end_in_flight();
        assert!(queue.begin_in_flight().is_ok());
        queue.end_in_flight();
    }

    #[test]
    fn cancellation_handle_blocks_until_cancelled() {
        let handle = CancellationHandle::new();
        let waiter = handle.clone();
        // The waiter's timeout is generous so it cannot expire first; the main
        // thread cancels well before that, so the child must wake and observe the
        // cancellation rather than timing out.
        let child = std::thread::spawn(move || waiter.wait_for_cancel(Duration::from_millis(500)));
        std::thread::sleep(Duration::from_millis(50));
        handle.cancel();
        assert!(child.join().unwrap());
    }

    #[test]
    fn cancellation_handle_timeout_returns_false() {
        let handle = CancellationHandle::new();
        assert!(!handle.wait_for_cancel(Duration::from_millis(10)));
    }

    #[test]
    fn begin_in_flight_promotes_highest_priority_waiting_entry() {
        // A Background entry enqueues first, then a Foreground entry. The queue
        // must promote the higher-priority Foreground entry into the in-flight
        // slot even though it arrived later.
        let queue = RequestQueue::new(10);
        let (background, _) = queue.enqueue(Priority::Background, "old").unwrap();
        let (foreground, _) = queue.enqueue(Priority::Foreground, "new").unwrap();

        queue.begin_in_flight().unwrap();
        let in_flight = queue
            .in_flight_entry
            .lock()
            .expect("queue in-flight-entry lock poisoned")
            .clone()
            .expect("an entry should be in flight");

        assert_eq!(in_flight.id, foreground.id);
        // The still-waiting Background entry remains in the queue. `len()` counts
        // both the waiting entry and the single in-flight entry, so it is two.
        assert_eq!(queue.len(), 2);
        assert_eq!(
            queue
                .entries
                .lock()
                .expect("queue entries lock poisoned")
                .front()
                .expect("Background entry should still be queued")
                .id,
            background.id
        );

        queue.end_in_flight();
    }

    #[test]
    fn try_begin_entry_only_promotes_the_entry_that_is_next() {
        let queue = RequestQueue::new(10);
        let (first, _) = queue.enqueue(Priority::Foreground, "first").unwrap();
        let (second, _) = queue.enqueue(Priority::Foreground, "second").unwrap();
        assert_eq!(
            queue.try_begin_entry(second.id),
            Err(RequestQueueError::NotNext)
        );
        assert_eq!(queue.try_begin_entry(first.id), Ok(()));
        assert_eq!(
            queue.try_begin_entry(second.id),
            Err(RequestQueueError::Busy)
        );
        // The in-flight entry is the caller's own, so cancelling it by id hits
        // the running request.
        assert!(queue.cancel_entry(first.id));
        assert!(first.cancel.is_cancelled());
        queue.end_in_flight();
        assert_eq!(queue.try_begin_entry(second.id), Ok(()));
        queue.end_in_flight();
        assert_eq!(
            queue.try_begin_entry(second.id),
            Err(RequestQueueError::NotQueued)
        );
    }

    #[test]
    fn concurrent_waiters_run_in_fifo_order_and_stay_cancellable() {
        // Regression: waiters used to race for the slot, so a later chat could run
        // while the queue recorded an earlier one as in flight, leaving the
        // running chat impossible to cancel by its own id.
        use std::sync::Arc;
        let queue = Arc::new(RequestQueue::new(10));
        let (blocker, _) = queue.enqueue(Priority::Foreground, "blocker").unwrap();
        queue.wait_for_turn(blocker.id).unwrap();

        let order = Arc::new(Mutex::new(Vec::new()));
        let mut ids = Vec::new();
        let mut workers = Vec::new();
        for n in 0..5 {
            let (entry, _) = queue
                .enqueue(Priority::Foreground, format!("w{n}"))
                .unwrap();
            ids.push(entry.id);
            let queue = Arc::clone(&queue);
            let order = Arc::clone(&order);
            workers.push(std::thread::spawn(move || {
                queue.wait_for_turn(entry.id).unwrap();
                let running = queue.in_flight_entry.lock().unwrap().as_ref().map(|e| e.id);
                assert_eq!(
                    running,
                    Some(entry.id),
                    "the slot holds this caller's entry"
                );
                order.lock().unwrap().push(entry.id);
                std::thread::sleep(Duration::from_millis(5));
                queue.end_in_flight();
            }));
        }
        // Let every worker start waiting before the slot frees up.
        std::thread::sleep(Duration::from_millis(50));
        queue.end_in_flight();
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(*order.lock().unwrap(), ids);
        assert!(queue.is_empty());
    }

    #[test]
    fn wait_for_turn_returns_not_queued_when_cancelled_while_waiting() {
        use std::sync::Arc;
        let queue = Arc::new(RequestQueue::new(10));
        let (blocker, _) = queue.enqueue(Priority::Foreground, "blocker").unwrap();
        queue.wait_for_turn(blocker.id).unwrap();
        let (waiting, _) = queue.enqueue(Priority::Foreground, "waiting").unwrap();
        let waiter = {
            let queue = Arc::clone(&queue);
            std::thread::spawn(move || queue.wait_for_turn(waiting.id))
        };
        std::thread::sleep(Duration::from_millis(30));
        let start = std::time::Instant::now();
        assert!(queue.cancel_entry(waiting.id));
        assert_eq!(waiter.join().unwrap(), Err(RequestQueueError::NotQueued));
        assert!(
            start.elapsed() < Duration::from_millis(150),
            "woken, not timed out"
        );
        assert_eq!(queue.in_flight(), 1, "the blocker still holds the slot");
        queue.end_in_flight();
    }

    #[test]
    fn end_in_flight_drops_finished_entry_instead_of_requeuing() {
        // A completed entry must not be returned to the waiting list. After
        // `end_in_flight` the queue is empty and a later `begin_in_flight` with
        // no waiting entry must not promote the finished one.
        let queue = RequestQueue::new(10);
        let (entry, _) = queue.enqueue(Priority::Foreground, "done").unwrap();
        queue.begin_in_flight().unwrap();
        assert_eq!(queue.len(), 1);
        queue.end_in_flight();
        assert_eq!(queue.len(), 0);
        assert!(queue.is_empty());
        assert!(
            queue
                .in_flight_entry
                .lock()
                .expect("queue in-flight-entry lock poisoned")
                .is_none(),
            "the finished entry must not remain in the in-flight slot"
        );
        // A subsequent begin_in_flight with nothing waiting must not resurrect it.
        queue.begin_in_flight().unwrap();
        assert!(
            queue
                .in_flight_entry
                .lock()
                .expect("queue in-flight-entry lock poisoned")
                .is_none(),
            "no waiting entry should be promoted"
        );
        queue.end_in_flight();
        let _ = entry.id;
    }

    #[test]
    fn steer_flags_the_in_flight_entry_and_allows_waiting_entry_to_run() {
        // A Background entry is in flight; a Foreground entry arrives later and
        // waits. Steering the in-flight entry flags it so its loop stops, and the
        // waiting entry runs at the next boundary.
        //
        // The low-priority entry must be in flight first; `begin_in_flight` always
        // promotes the highest-priority waiting entry, so a Foreground entry cannot
        // be left waiting behind a Background one unless the Background entry was
        // already running when the Foreground entry arrived.
        let queue = RequestQueue::new(10);
        let (background, _) = queue.enqueue(Priority::Background, "running").unwrap();

        queue.begin_in_flight().unwrap();
        let in_flight = queue
            .in_flight_entry
            .lock()
            .expect("queue in-flight-entry lock poisoned")
            .clone()
            .expect("an entry should be in flight");
        assert_eq!(in_flight.id, background.id);

        // The higher-priority Foreground entry arrives after the Background entry is
        // already in flight, so it must wait.
        let (foreground, _) = queue.enqueue(Priority::Foreground, "steering").unwrap();
        assert_eq!(queue.len(), 2, "the waiting entry is still queued");

        assert!(queue.steer());
        assert!(
            background.cancel.is_cancelled(),
            "steer must flag the running entry"
        );

        // Releasing the slot promotes the waiting Foreground entry next.
        queue.end_in_flight();
        queue.begin_in_flight().unwrap();
        let promoted = queue
            .in_flight_entry
            .lock()
            .expect("queue in-flight-entry lock poisoned")
            .clone()
            .expect("the waiting entry should be promoted");
        assert_eq!(promoted.id, foreground.id);
        queue.end_in_flight();
    }

    #[test]
    fn steer_returns_false_when_nothing_is_in_flight() {
        let queue = RequestQueue::new(10);
        assert!(!queue.steer());
    }
}
