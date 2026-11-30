//! Cleanups in progress and whether the index is being loaded or is suspended.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct Runs {
    next: u64,
    /// Items done and total of each cleanup.
    running: BTreeMap<u64, (usize, usize)>,
    any: bool,
}

#[derive(Default)]
pub struct Activity {
    runs: Mutex<Runs>,
    on_idle: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

impl Activity {
    pub fn set_on_idle(&self, f: impl Fn() + Send + Sync + 'static) {
        let _ = self.on_idle.set(Box::new(f));
    }

    /// The cleanup is in progress until the guard is dropped.
    pub fn begin(self: &Arc<Self>) -> CleaningGuard {
        let mut runs = lock(&self.runs);
        runs.next += 1;
        runs.any = true;
        let id = runs.next;
        runs.running.insert(id, (0, 0));
        CleaningGuard {
            activity: self.clone(),
            id,
        }
    }

    pub fn cleaning(&self) -> bool {
        !lock(&self.runs).running.is_empty()
    }

    /// Something was cleaned since the app started.
    pub fn any(&self) -> bool {
        lock(&self.runs).any
    }

    /// Of all the cleanups in progress, once their size is known.
    pub fn percent(&self) -> Option<u8> {
        let runs = lock(&self.runs);
        let (done, total) = runs
            .running
            .values()
            .fold((0, 0), |(d, t), (a, b)| (d + a, t + b));
        (total > 0).then(|| (done.min(total) * 100 / total) as u8)
    }
}

pub struct CleaningGuard {
    activity: Arc<Activity>,
    id: u64,
}

impl CleaningGuard {
    pub fn progress(&self, done: usize, total: usize) {
        if let Some(p) = lock(&self.activity.runs).running.get_mut(&self.id) {
            *p = (done, total);
        }
    }
}

impl Drop for CleaningGuard {
    fn drop(&mut self) {
        let idle = {
            let mut runs = lock(&self.activity.runs);
            runs.running.remove(&self.id);
            runs.running.is_empty()
        };
        if idle {
            if let Some(f) = self.activity.on_idle.get() {
                f();
            }
        }
    }
}

#[derive(Default)]
struct Gate {
    loading: usize,
    suspended: bool,
    working: bool,
}

/// Coordinates those who load, change and drop the index in memory.
#[derive(Default)]
pub struct IndexGate {
    gate: Mutex<Gate>,
    changed: Condvar,
}

impl IndexGate {
    pub fn loading(self: &Arc<Self>) -> Arc<LoadingGuard> {
        lock(&self.gate).loading += 1;
        Arc::new(LoadingGuard(self.clone()))
    }

    pub fn is_loading(&self) -> bool {
        lock(&self.gate).loading > 0
    }

    pub fn suspended(&self) -> bool {
        lock(&self.gate).suspended
    }

    pub fn set_suspended(&self, on: bool) {
        lock(&self.gate).suspended = on;
        self.changed.notify_all();
    }

    /// `None` while the index is suspended.
    pub fn work(self: &Arc<Self>) -> Option<WorkGuard> {
        let mut g = lock(&self.gate);
        if g.suspended {
            return None;
        }
        g.working = true;
        Some(WorkGuard(self.clone()))
    }

    /// Waits until `done`, or until nobody is loading.
    pub fn wait_loaded(&self, done: impl Fn() -> bool, max: Duration) {
        let deadline = Instant::now() + max;
        while self.is_loading() && !done() && Instant::now() < deadline {
            let g = lock(&self.gate);
            drop(self.changed.wait_timeout(g, Duration::from_millis(50)));
        }
    }

    /// Waits until nobody loads or changes the index; false if it was resumed meanwhile.
    pub fn wait_quiet(&self) -> bool {
        let mut g = lock(&self.gate);
        while g.suspended && (g.loading > 0 || g.working) {
            g = self.changed.wait(g).unwrap_or_else(PoisonError::into_inner);
        }
        g.suspended
    }
}

pub struct LoadingGuard(Arc<IndexGate>);

impl Drop for LoadingGuard {
    fn drop(&mut self) {
        lock(&self.0.gate).loading -= 1;
        self.0.changed.notify_all();
    }
}

pub struct WorkGuard(Arc<IndexGate>);

impl Drop for WorkGuard {
    fn drop(&mut self) {
        lock(&self.0.gate).working = false;
        self.0.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn idle_is_reported_when_the_last_cleanup_ends() {
        let activity = Arc::new(Activity::default());
        let idle = Arc::new(AtomicUsize::new(0));
        let seen = idle.clone();
        activity.set_on_idle(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        assert!(!activity.any());
        let a = activity.begin();
        let b = activity.begin();
        drop(a);
        assert!(activity.cleaning());
        assert_eq!(idle.load(Ordering::SeqCst), 0);
        drop(b);
        assert!(!activity.cleaning() && activity.any());
        assert_eq!(idle.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_percentage_adds_up_every_cleanup() {
        let activity = Arc::new(Activity::default());
        let a = activity.begin();
        assert_eq!(activity.percent(), None);
        a.progress(1, 4);
        assert_eq!(activity.percent(), Some(25));
        let b = activity.begin();
        b.progress(4, 4);
        assert_eq!(activity.percent(), Some(62));
    }

    #[test]
    fn a_suspended_index_is_not_changed_and_is_dropped_only_when_quiet() {
        let gate = Arc::new(IndexGate::default());
        let work = gate.work().expect("sin suspender se trabaja");
        gate.set_suspended(true);
        assert!(gate.work().is_none());
        let waiter = {
            let gate = gate.clone();
            std::thread::spawn(move || gate.wait_quiet())
        };
        std::thread::sleep(Duration::from_millis(30));
        assert!(!waiter.is_finished(), "aún hay un lote en curso");
        drop(work);
        assert!(waiter.join().unwrap());
    }

    #[test]
    fn resuming_cancels_a_pending_drop() {
        let gate = Arc::new(IndexGate::default());
        let loading = gate.loading();
        gate.set_suspended(true);
        let waiter = {
            let gate = gate.clone();
            std::thread::spawn(move || gate.wait_quiet())
        };
        gate.set_suspended(false);
        assert!(!waiter.join().unwrap());
        drop(loading);
        assert!(!gate.is_loading());
    }
}
