//! Pure headless state machine for undo toasts, wrapping `nsh_base::ToastManager`.
//!
//! Callbacks are extracted from the store and returned to the caller so they
//! always execute *outside* any borrow of the store (safe against re-entrant
//! calls such as an `on_commit` or `on_undo` handler scheduling another toast).

use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use nsh_base::{ToastManager, ToastMotion, ToastOptions, ToastTransitionStatus};
use nsh_core::prelude::*;
use nsh_core::time::Instant;

/// Default auto-commit countdown in milliseconds (5 seconds).
pub const DEFAULT_UNDO_TIMEOUT_MS: u32 = 5_000;

/// Default auto-commit countdown duration (5 seconds).
pub const DEFAULT_UNDO_TIMEOUT: Duration = Duration::from_millis(DEFAULT_UNDO_TIMEOUT_MS as u64);

/// Terminal outcome of an undo toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
#[non_exhaustive]
pub enum UndoOutcome {
    /// The user activated Undo; the reversible change was rolled back.
    Undone,
    /// The undo window ended (timeout, dismiss, replacement, or flush); the
    /// deferred change was committed.
    Committed,
}

/// Visual style of the countdown indicator inside [`super::UndoToast`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
#[non_exhaustive]
pub enum UndoProgressVariant {
    /// Circular countdown ring on the leading edge wrapping the remaining whole
    /// seconds (Telegram-style, default).
    #[default]
    Ring,
    /// Slim horizontal progress bar along the bottom edge of the toast card.
    Bar,
}

/// Configuration and callbacks for an undo toast shown by [`super::show_undo_toast`]
/// (or TSX `undoToast(options)`).
///
/// Build in Rust with [`UndoToastOptions::new`]:
/// ```ignore
/// UndoToastOptions::new("Recording deleted")
///     .description("Weekly standup")
///     .undo_label("Undo")
///     .timeout(Duration::from_secs(5))
///     .on_undo(move || restore())
///     .on_commit(move || delete_permanently())
/// ```
#[non_exhaustive]
pub struct UndoToastOptions {
    /// Primary message describing the reversible action (e.g. `"Item deleted"`).
    pub title: SharedString,
    /// Optional secondary detail under the title.
    pub description: Option<SharedString>,
    /// Label of the Undo action (default `"Undo"`).
    pub undo_label: SharedString,
    /// Accessible label for the optional close button (default `"Dismiss"`).
    pub dismiss_label: SharedString,
    /// Whether to display an explicit close button alongside Undo (default
    /// `false`, matching Telegram's minimal layout; swipe/Escape still dismiss).
    pub close_button: bool,
    /// Whether to display the countdown indicator when a finite timeout is
    /// set (default `true`).
    pub show_progress: bool,
    /// Time before the toast auto-commits. `Some(duration)` auto-commits after
    /// `duration`; `None` stays open until undone, dismissed, or flushed.
    /// Defaults to `Some(DEFAULT_UNDO_TIMEOUT)`.
    pub timeout: Option<Duration>,
    /// Optional stable identifier. Showing another toast with the same `id`
    /// commits and replaces the previous one.
    pub id: Option<SharedString>,
    pub(crate) on_undo: Option<Box<dyn FnOnce()>>,
    pub(crate) on_commit: Option<Box<dyn FnOnce()>>,
}

impl fmt::Debug for UndoToastOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UndoToastOptions")
            .field("title", &self.title)
            .field("description", &self.description)
            .field("undo_label", &self.undo_label)
            .field("dismiss_label", &self.dismiss_label)
            .field("close_button", &self.close_button)
            .field("show_progress", &self.show_progress)
            .field("timeout", &self.timeout)
            .field("id", &self.id)
            .field("has_on_undo", &self.on_undo.is_some())
            .field("has_on_commit", &self.on_commit.is_some())
            .finish()
    }
}

impl Default for UndoToastOptions {
    fn default() -> Self {
        Self::new("")
    }
}

impl UndoToastOptions {
    /// Creates an undo toast with `title` and a 5-second auto-commit countdown.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            undo_label: SharedString::from("Undo"),
            dismiss_label: SharedString::from("Dismiss"),
            close_button: false,
            show_progress: true,
            timeout: Some(DEFAULT_UNDO_TIMEOUT),
            id: None,
            on_undo: None,
            on_commit: None,
        }
    }

    /// Sets secondary text shown under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the label of the Undo action (default `"Undo"`).
    pub fn undo_label(mut self, label: impl Into<SharedString>) -> Self {
        self.undo_label = label.into();
        self
    }

    /// Sets the accessible label of the optional close button (default `"Dismiss"`).
    pub fn dismiss_label(mut self, label: impl Into<SharedString>) -> Self {
        self.dismiss_label = label.into();
        self
    }

    /// Shows or hides the explicit close button (default `false`).
    pub fn close_button(mut self, show: bool) -> Self {
        self.close_button = show;
        self
    }

    /// Shows or hides the countdown indicator (default `true`).
    pub fn show_progress(mut self, show: bool) -> Self {
        self.show_progress = show;
        self
    }

    /// Sets the countdown duration (`Some(duration)`), or `None` to stay until
    /// manually undone, dismissed, or flushed.
    pub fn timeout(mut self, timeout: impl Into<Option<Duration>>) -> Self {
        self.timeout = timeout.into();
        self
    }

    /// Keeps the toast open until explicitly undone, dismissed, or flushed.
    pub fn persistent(mut self) -> Self {
        self.timeout = None;
        self
    }

    /// Sets a stable identifier. Pushing an active `id` commits and replaces
    /// the previous toast.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Registers the callback invoked once if the user activates Undo.
    pub fn on_undo(mut self, f: impl FnOnce() + 'static) -> Self {
        self.on_undo = Some(Box::new(f));
        self
    }

    /// Registers the callback invoked once if the undo window finishes without
    /// Undo (timeout, swipe/close/Escape, replacement, or unmount flush).
    pub fn on_commit(mut self, f: impl FnOnce() + 'static) -> Self {
        self.on_commit = Some(Box::new(f));
        self
    }
}

/// Static display metadata carried by a managed toast entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ToastItem {
    pub(crate) seq: u64,
    pub(crate) title: SharedString,
    pub(crate) description: Option<SharedString>,
    pub(crate) undo_label: SharedString,
    pub(crate) dismiss_label: SharedString,
    pub(crate) close_button: bool,
    pub(crate) show_progress: bool,
}

/// Immutable snapshot of a visible undo toast rendered by [`super::UndoToaster`].
/// Progress and remaining-seconds updates travel through dedicated per-seq
/// signals so countdown ticks never re-run title or layout bindings.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ToastSnapshot {
    pub(crate) seq: u64,
    pub(crate) id: SharedString,
    pub(crate) title: SharedString,
    pub(crate) description: Option<SharedString>,
    pub(crate) undo_label: SharedString,
    pub(crate) dismiss_label: SharedString,
    pub(crate) close_button: bool,
    pub(crate) status: ToastTransitionStatus,
    pub(crate) settled: bool,
}

/// Deferred callback returned by the store so callers invoke it outside borrows.
pub(crate) type PendingCallback = Box<dyn FnOnce()>;

struct Callbacks {
    on_undo: Option<PendingCallback>,
    on_commit: Option<PendingCallback>,
}

struct Countdown {
    total: Option<Duration>,
    remaining: Option<Duration>,
    last_tick: Instant,
    status: ToastTransitionStatus,
    show_progress: bool,
    settled: Option<UndoOutcome>,
}

impl Countdown {
    fn progress(&self) -> Option<f32> {
        if !self.show_progress {
            return None;
        }
        let total = self.total?;
        let remaining = self.remaining?;
        if total.is_zero() {
            return Some(0.0);
        }
        Some((remaining.as_secs_f32() / total.as_secs_f32()).clamp(0.0, 1.0))
    }

    /// Remaining whole seconds rounded up (`5.0s..4.01s -> 5`, `0.0s -> 0`),
    /// shown inside the circular countdown ring.
    fn remaining_seconds(&self) -> Option<u32> {
        if !self.show_progress {
            return None;
        }
        let _total = self.total?;
        let remaining = self.remaining?;
        let ms = remaining.as_millis();
        Some(ms.div_ceil(1000).min(u128::from(u32::MAX)) as u32)
    }
}

/// Initial state returned when a toast is pushed into [`UndoToastStore`].
pub(crate) struct PushOutcome {
    pub(crate) seq: u64,
    pub(crate) initial_progress: Option<f32>,
    pub(crate) initial_seconds: Option<u32>,
    pub(crate) replaced_commit: Option<PendingCallback>,
}

/// Result of advancing [`UndoToastStore`] to a new timestamp.
pub(crate) struct AdvanceOutcome {
    /// Membership, lifecycle status, or settled flags changed.
    pub(crate) list_changed: bool,
    /// `(seq, progress)` pairs whose countdown progress changed this tick.
    pub(crate) progress_updates: Vec<(u64, Option<f32>)>,
    /// `(seq, remaining_seconds)` pairs whose whole-second readout changed.
    pub(crate) seconds_updates: Vec<(u64, Option<u32>)>,
    /// Removed sequence numbers whose per-item signals should be dropped.
    pub(crate) removed_seqs: Vec<u64>,
    /// Settlement callbacks to run after releasing the store borrow.
    pub(crate) callbacks: Vec<PendingCallback>,
}

/// Pure headless store managing ordered undo toasts, countdown progress, and
/// exactly-once mutually exclusive `on_undo` / `on_commit` settlement.
pub(crate) struct UndoToastStore {
    manager: ToastManager<SharedString, ToastItem>,
    countdowns: HashMap<u64, Countdown>,
    callbacks: HashMap<u64, Callbacks>,
    next_seq: u64,
}

impl UndoToastStore {
    pub(crate) fn new(motion: ToastMotion) -> Self {
        Self {
            manager: ToastManager::new(motion),
            countdowns: HashMap::new(),
            callbacks: HashMap::new(),
            next_seq: 0,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.manager.is_empty()
    }

    /// Pushes a new undo toast. If `id` is already mounted and unsettled, the
    /// replaced toast settles as [`UndoOutcome::Committed`] and its `on_commit`
    /// callback is returned alongside the new toast's initial countdown state.
    pub(crate) fn push(
        &mut self,
        id: SharedString,
        options: UndoToastOptions,
        now: Instant,
    ) -> PushOutcome {
        self.next_seq += 1;
        let seq = self.next_seq;
        let item = ToastItem {
            seq,
            title: options.title,
            description: options.description,
            undo_label: options.undo_label,
            dismiss_label: options.dismiss_label,
            close_button: options.close_button,
            show_progress: options.show_progress,
        };
        let countdown = Countdown {
            total: options.timeout,
            remaining: options.timeout,
            last_tick: now,
            status: ToastTransitionStatus::Starting,
            show_progress: options.show_progress,
            settled: None,
        };
        let initial_progress = countdown.progress();
        let initial_seconds = countdown.remaining_seconds();
        self.countdowns.insert(seq, countdown);
        self.callbacks.insert(
            seq,
            Callbacks {
                on_undo: options.on_undo,
                on_commit: options.on_commit,
            },
        );

        let replaced = self
            .manager
            .push(id, item, ToastOptions::timeout(options.timeout), now);

        let replaced_commit = replaced.and_then(|old| {
            let cb = self.settle_seq(old.seq, UndoOutcome::Committed);
            self.countdowns.remove(&old.seq);
            cb
        });

        PushOutcome {
            seq,
            initial_progress,
            initial_seconds,
            replaced_commit,
        }
    }

    /// Triggers Undo for toast `id`. Returns `Some(callback)` if the toast was
    /// still pending and had an `on_undo` handler; no-op if already settled.
    pub(crate) fn trigger_undo(
        &mut self,
        id: &str,
        now: Instant,
    ) -> (bool, Option<PendingCallback>) {
        let Some((key, seq, status)) = self.find_by_id(id) else {
            return (false, None);
        };
        if status == ToastTransitionStatus::Ending || self.is_settled(seq) {
            return (false, None);
        }
        let cb = self.settle_seq(seq, UndoOutcome::Undone);
        let changed = self.manager.dismiss(&key, now) || cb.is_some();
        (changed, cb)
    }

    /// Commits and dismisses toast `id`. Runs `on_commit` once if pending.
    pub(crate) fn commit(&mut self, id: &str, now: Instant) -> (bool, Option<PendingCallback>) {
        let Some((key, seq, _)) = self.find_by_id(id) else {
            return (false, None);
        };
        let was_settled = self.is_settled(seq);
        let cb = self.settle_seq(seq, UndoOutcome::Committed);
        if let Some(cd) = self.countdowns.get_mut(&seq) {
            cd.remaining = cd.total.map(|_| Duration::ZERO);
        }
        let dismissed = self.manager.dismiss(&key, now);
        (dismissed || !was_settled, cb)
    }

    /// Silently cancels and dismisses toast `id` without running either
    /// `on_undo` or `on_commit`.
    pub(crate) fn cancel(&mut self, id: &str, now: Instant) -> bool {
        let Some((key, seq, _)) = self.find_by_id(id) else {
            return false;
        };
        let was_settled = self.is_settled(seq);
        self.callbacks.remove(&seq);
        if let Some(cd) = self.countdowns.get_mut(&seq) {
            cd.settled = Some(UndoOutcome::Committed);
        }
        self.manager.dismiss(&key, now) || !was_settled
    }

    /// Commits and dismisses the newest non-ending toast (used for Escape).
    pub(crate) fn dismiss_newest(&mut self, now: Instant) -> (bool, Option<PendingCallback>) {
        let newest = self
            .manager
            .iter()
            .rev()
            .find(|(_, _, status)| *status != ToastTransitionStatus::Ending)
            .map(|(id, _, _)| id.clone());
        match newest {
            Some(id) => self.commit(&id, now),
            None => (false, None),
        }
    }

    /// Commits every unsettled toast in oldest-first order and dismisses all
    /// toasts. Used on unmount flush or explicit `flushUndoToasts()`.
    pub(crate) fn flush_all(&mut self, now: Instant) -> (bool, Vec<PendingCallback>) {
        let seqs: Vec<u64> = self.manager.iter().map(|(_, item, _)| item.seq).collect();
        let mut callbacks = Vec::new();
        let mut settled_any = false;
        for seq in seqs {
            if !self.is_settled(seq) {
                settled_any = true;
                if let Some(cb) = self.settle_seq(seq, UndoOutcome::Committed) {
                    callbacks.push(cb);
                }
            }
            if let Some(cd) = self.countdowns.get_mut(&seq) {
                cd.remaining = cd.total.map(|_| Duration::ZERO);
            }
        }
        let dismissed = !self.manager.dismiss_all(now).is_empty();
        (dismissed || settled_any, callbacks)
    }

    /// Drops all unsettled callbacks silently (used when `flush_on_unmount` is
    /// explicitly disabled).
    pub(crate) fn cancel_all(&mut self, now: Instant) {
        self.callbacks.clear();
        for cd in self.countdowns.values_mut() {
            cd.settled = Some(UndoOutcome::Committed);
        }
        let _ = self.manager.dismiss_all(now);
    }

    /// Advances the lifecycle and countdowns to `now`; timeouts and countdown
    /// readouts pause while `paused` is `true`.
    pub(crate) fn advance(&mut self, now: Instant, paused: bool) -> AdvanceOutcome {
        let adv = self.manager.advance(now, paused);
        let mut list_changed = adv.changed;
        let mut progress_updates = Vec::new();
        let mut seconds_updates = Vec::new();
        let mut callbacks = Vec::new();

        // Commit any toasts whose timeout just ran out.
        for ending_id in &adv.ending {
            if let Some((_, seq, _)) = self.find_by_id(ending_id) {
                if !self.is_settled(seq) {
                    list_changed = true;
                    if let Some(cb) = self.settle_seq(seq, UndoOutcome::Committed) {
                        callbacks.push(cb);
                    }
                }
                if let Some(cd) = self.countdowns.get_mut(&seq) {
                    cd.remaining = cd.total.map(|_| Duration::ZERO);
                }
            }
        }

        // Update remaining progress and whole-second counter for mounted toasts.
        let active: Vec<(u64, ToastTransitionStatus)> = self
            .manager
            .iter()
            .map(|(_, item, status)| (item.seq, status))
            .collect();

        for (seq, status) in active {
            if let Some(cd) = self.countdowns.get_mut(&seq) {
                let prev_progress = cd.progress();
                let prev_seconds = cd.remaining_seconds();
                let delta = now.saturating_duration_since(cd.last_tick);
                cd.last_tick = now;

                if cd.status == ToastTransitionStatus::Present
                    && !paused
                    && cd.settled.is_none()
                    && let Some(rem) = &mut cd.remaining
                {
                    *rem = rem.saturating_sub(delta);
                }
                cd.status = status;
                if status == ToastTransitionStatus::Ending
                    && cd.settled == Some(UndoOutcome::Committed)
                {
                    cd.remaining = cd.total.map(|_| Duration::ZERO);
                }

                let next_progress = cd.progress();
                if next_progress != prev_progress {
                    progress_updates.push((seq, next_progress));
                }
                let next_seconds = cd.remaining_seconds();
                if next_seconds != prev_seconds {
                    seconds_updates.push((seq, next_seconds));
                }
            }
        }

        // Clean up removed entries and act as a safety net if exit_duration == 0.
        let mut removed_seqs = Vec::with_capacity(adv.removed.len());
        for (_, item) in adv.removed {
            if let Some(cb) = self.settle_seq(item.seq, UndoOutcome::Committed) {
                callbacks.push(cb);
            }
            self.countdowns.remove(&item.seq);
            removed_seqs.push(item.seq);
        }

        AdvanceOutcome {
            list_changed,
            progress_updates,
            seconds_updates,
            removed_seqs,
            callbacks,
        }
    }

    /// Snapshots the visible toasts (up to `limit` non-ending + any ending),
    /// oldest first.
    pub(crate) fn visible(&self, limit: usize) -> Vec<ToastSnapshot> {
        self.manager
            .visible(limit.max(1))
            .map(|(id, item, status)| ToastSnapshot {
                seq: item.seq,
                id: id.clone(),
                title: item.title.clone(),
                description: item.description.clone(),
                undo_label: item.undo_label.clone(),
                dismiss_label: item.dismiss_label.clone(),
                close_button: item.close_button,
                status,
                settled: self.is_settled(item.seq),
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn progress_of(&self, seq: u64) -> Option<f32> {
        self.countdowns.get(&seq).and_then(Countdown::progress)
    }

    #[cfg(test)]
    pub(crate) fn seconds_of(&self, seq: u64) -> Option<u32> {
        self.countdowns
            .get(&seq)
            .and_then(Countdown::remaining_seconds)
    }

    fn find_by_id(&self, id: &str) -> Option<(SharedString, u64, ToastTransitionStatus)> {
        self.manager
            .iter()
            .find(|(k, _, _)| k.as_ref() == id)
            .map(|(k, item, status)| (k.clone(), item.seq, status))
    }

    fn is_settled(&self, seq: u64) -> bool {
        self.countdowns
            .get(&seq)
            .is_some_and(|cd| cd.settled.is_some())
    }

    fn settle_seq(&mut self, seq: u64, outcome: UndoOutcome) -> Option<PendingCallback> {
        if let Some(cd) = self.countdowns.get_mut(&seq) {
            if cd.settled.is_some() {
                return None;
            }
            cd.settled = Some(outcome);
        }
        let cbs = self.callbacks.remove(&seq)?;
        match outcome {
            UndoOutcome::Undone => cbs.on_undo,
            UndoOutcome::Committed => cbs.on_commit,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    fn motion() -> ToastMotion {
        ToastMotion {
            duration: Duration::from_millis(200),
            exit_duration: Duration::from_millis(150),
            ..ToastMotion::sonner()
        }
    }

    #[test]
    fn timeout_commits_once_and_pauses_while_hovered() {
        let m = motion();
        let mut store = UndoToastStore::new(m);
        let t0 = Instant::now();
        let undone = Rc::new(Cell::new(0u32));
        let committed = Rc::new(Cell::new(0u32));

        let (u, c) = (undone.clone(), committed.clone());
        let pushed = store.push(
            "a".into(),
            UndoToastOptions::new("Deleted")
                .timeout(Duration::from_secs(5))
                .on_undo(move || u.set(u.get() + 1))
                .on_commit(move || c.set(c.get() + 1)),
            t0,
        );
        assert!(pushed.replaced_commit.is_none());
        assert_eq!(pushed.initial_progress, Some(1.0));
        assert_eq!(pushed.initial_seconds, Some(5));
        let seq = pushed.seq;

        // Finish entering transition.
        let t1 = t0 + m.duration;
        let adv = store.advance(t1, false);
        assert!(adv.list_changed);
        assert!(adv.callbacks.is_empty());
        assert_eq!(store.progress_of(seq), Some(1.0));
        assert_eq!(store.seconds_of(seq), Some(5));

        // 2 seconds pass unpaused -> 60% remaining, 3s left.
        let t2 = t1 + Duration::from_secs(2);
        let adv = store.advance(t2, false);
        assert!(adv.callbacks.is_empty());
        let p = store.progress_of(seq).unwrap();
        assert!((p - 0.6).abs() < 0.01, "expected ~0.6, got {p}");
        assert_eq!(store.seconds_of(seq), Some(3));

        // 4 seconds pass while paused (hovered) -> still 60% & 3s, no commit.
        let t3 = t2 + Duration::from_secs(4);
        let adv = store.advance(t3, true);
        assert!(adv.callbacks.is_empty());
        let p_paused = store.progress_of(seq).unwrap();
        assert!((p_paused - 0.6).abs() < 0.01);
        assert_eq!(store.seconds_of(seq), Some(3));

        // Remaining 3 seconds pass unpaused -> commits immediately on entering Ending.
        let t4 = t3 + Duration::from_secs(3);
        let adv = store.advance(t4, false);
        assert_eq!(adv.callbacks.len(), 1);
        for cb in adv.callbacks {
            cb();
        }
        assert_eq!(committed.get(), 1);
        assert_eq!(undone.get(), 0);

        // Clicking Undo during exit transition is a safe no-op.
        let (changed, late_undo) = store.trigger_undo("a", t4 + Duration::from_millis(50));
        assert!(!changed);
        assert!(late_undo.is_none());

        // Exit completes -> removed, no duplicate commit.
        let adv = store.advance(t4 + m.exit_duration, false);
        assert!(adv.callbacks.is_empty());
        assert!(store.is_empty());
        assert_eq!(committed.get(), 1);
    }

    #[test]
    fn undo_prevents_commit_and_cannot_fire_twice() {
        let m = motion();
        let mut store = UndoToastStore::new(m);
        let t0 = Instant::now();
        let undone = Rc::new(Cell::new(0u32));
        let committed = Rc::new(Cell::new(0u32));

        let (u, c) = (undone.clone(), committed.clone());
        store.push(
            "a".into(),
            UndoToastOptions::new("Archived")
                .timeout(Duration::from_secs(5))
                .on_undo(move || u.set(u.get() + 1))
                .on_commit(move || c.set(c.get() + 1)),
            t0,
        );
        let t1 = t0 + m.duration;
        store.advance(t1, false);

        let (changed, cb) = store.trigger_undo("a", t1 + Duration::from_millis(100));
        assert!(changed);
        cb.unwrap()();
        assert_eq!(undone.get(), 1);
        assert_eq!(committed.get(), 0);

        // Second Undo attempt or flush does nothing.
        let (changed2, cb2) = store.trigger_undo("a", t1 + Duration::from_millis(120));
        assert!(!changed2);
        assert!(cb2.is_none());

        let (_, flushed) = store.flush_all(t1 + Duration::from_millis(130));
        assert!(flushed.is_empty());

        let adv = store.advance(t1 + Duration::from_secs(10), false);
        assert!(adv.callbacks.is_empty());
        assert_eq!(undone.get(), 1);
        assert_eq!(committed.get(), 0);
    }

    #[test]
    fn duplicate_id_commits_replaced_toast() {
        let m = motion();
        let mut store = UndoToastStore::new(m);
        let t0 = Instant::now();
        let first_committed = Rc::new(Cell::new(false));
        let second_undone = Rc::new(Cell::new(false));

        let c1 = first_committed.clone();
        store.push(
            "same".into(),
            UndoToastOptions::new("First").on_commit(move || c1.set(true)),
            t0,
        );

        let u2 = second_undone.clone();
        let pushed = store.push(
            "same".into(),
            UndoToastOptions::new("Second").on_undo(move || u2.set(true)),
            t0 + Duration::from_millis(50),
        );
        pushed.replaced_commit.expect("replaced toast must commit")();
        assert!(first_committed.get());

        let (_, cb) = store.trigger_undo("same", t0 + Duration::from_millis(100));
        cb.unwrap()();
        assert!(second_undone.get());
    }

    #[test]
    fn flush_commits_all_in_order_and_cancel_is_silent() {
        let m = motion();
        let mut store = UndoToastStore::new(m);
        let t0 = Instant::now();
        let log = Rc::new(std::cell::RefCell::new(Vec::<&'static str>::new()));

        let l1 = log.clone();
        store.push(
            "1".into(),
            UndoToastOptions::new("One").on_commit(move || l1.borrow_mut().push("1")),
            t0,
        );
        let l2 = log.clone();
        store.push(
            "2".into(),
            UndoToastOptions::new("Two").on_commit(move || l2.borrow_mut().push("2")),
            t0,
        );
        let l3 = log.clone();
        store.push(
            "3".into(),
            UndoToastOptions::new("Three").on_commit(move || l3.borrow_mut().push("3")),
            t0,
        );

        assert!(store.cancel("2", t0));

        let (changed, cbs) = store.flush_all(t0);
        assert!(changed);
        for cb in cbs {
            cb();
        }
        assert_eq!(*log.borrow(), vec!["1", "3"]);
    }
}
