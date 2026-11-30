//! Low space alerts of the tray, and what the index says could be recovered.

use chrono::Utc;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

use crate::dev_cleaner::schema::{DevScanReport, SafetyLevel};
use crate::diagnostics;
use crate::reconcile::queue::{BackgroundIoGuard, ReconcilePriority};
use crate::reconcile::triggers::DiskSpaceProvider;
use crate::scanner::derived::volume_root_of_path;
use crate::scanner::drives::{DriveInfo, DriveKind};
use crate::scheduled::session;
use crate::settings::LowSpaceSettings;

use super::lifecycle::Shell;
use super::low_space::{free_percent, is_low, should_notify, AlertMark};
use super::shell::WinShell;
use super::store::Store;
use super::tray_model::TrayDrive;
use super::{game_watch, index, toasts, Background};

const ESTIMATES_EVERY: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Recoverable {
    pub safe: u64,
    pub review: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Estimates {
    pub total: Recoverable,
    pub by_drive: HashMap<String, Recoverable>,
}

impl Estimates {
    pub fn from_report(report: &DevScanReport) -> Self {
        let mut out = Self::default();
        for c in &report.candidates {
            let drive = volume_root_of_path(c.path.as_ref());
            let add = |r: &mut Recoverable| match c.nivel {
                SafetyLevel::Seguro => r.safe += c.size_bytes,
                SafetyLevel::Revisar => r.review += c.size_bytes,
                SafetyLevel::Nunca => {}
            };
            add(&mut out.total);
            if let Some(d) = drive {
                add(out.by_drive.entry(d).or_default());
            }
        }
        out
    }
}

#[derive(Default)]
pub struct EstimateCache {
    value: Mutex<Estimates>,
    last: Mutex<Option<Instant>>,
    busy: AtomicBool,
}

impl EstimateCache {
    pub fn get(&self) -> Estimates {
        self.value.lock().map(|v| v.clone()).unwrap_or_default()
    }

    /// The next tick computes them again.
    pub fn invalidate(&self) {
        if let Ok(mut l) = self.last.lock() {
            *l = None;
        }
    }
}

/// Recomputes the estimates in the background when they are old. Reads the index only.
pub fn refresh_estimates(app: &AppHandle) {
    let state = app.state::<Background>();
    let cache = &state.estimates;
    let due = cache
        .last
        .lock()
        .is_ok_and(|l| l.is_none_or(|t| t.elapsed() >= ESTIMATES_EVERY));
    if !due
        || !index::in_memory(app)
        || state.index.suspended()
        || state.index.is_loading()
        || state.activity.cleaning()
        || game_watch::quiet(app)
        || cache.busy.swap(true, Ordering::SeqCst)
    {
        return;
    }
    if let Ok(mut l) = cache.last.lock() {
        *l = Some(Instant::now());
    }
    let worker = app.clone();
    let spawned = std::thread::Builder::new()
        .name("recoverable-estimate".to_string())
        .spawn(move || {
            let _io = BackgroundIoGuard::enter_if_low_priority(ReconcilePriority::Low);
            let cache = &worker.state::<Background>().estimates;
            match session::dev_report(&worker) {
                Ok(report) => {
                    if let Ok(mut v) = cache.value.lock() {
                        *v = Estimates::from_report(&report);
                    }
                }
                Err(e) => diagnostics::log_warn(&format!("Estimación para la bandeja: {e}")),
            }
            cache.busy.store(false, Ordering::SeqCst);
        });
    if spawned.is_err() {
        cache.busy.store(false, Ordering::SeqCst);
    }
}

/// Fixed drives, with whether each one is low.
pub fn read_drives(
    drives: &[DriveInfo],
    provider: &dyn DiskSpaceProvider,
    settings: &LowSpaceSettings,
) -> Vec<TrayDrive> {
    drives
        .iter()
        .filter(|d| d.available && d.kind == DriveKind::Fixed)
        .filter_map(|d| {
            let (total, free) = provider.query_space(&d.root_path)?;
            Some(TrayDrive {
                low: is_low(total, free, &settings.for_drive(&d.root_path)),
                root: d.root_path.clone(),
                total,
                free,
            })
        })
        .collect()
}

/// Drives to notify now. Marks them, so that they stay quiet until it makes sense to insist.
pub fn due(drives: &[TrayDrive], store: &mut Store, now: i64) -> Vec<TrayDrive> {
    drives
        .iter()
        .filter(|d| {
            let percent = free_percent(d.total, d.free);
            let notify = d.low && should_notify(store.alerts.get(&d.root), now, percent);
            if notify {
                store
                    .alerts
                    .insert(d.root.clone(), AlertMark { at: now, percent });
            }
            notify
        })
        .cloned()
        .collect()
}

/// Called by the free space check that already runs every minute. Only notifies in the tray.
pub fn check(app: &AppHandle, drives: &[DriveInfo], provider: &dyn DiskSpaceProvider) {
    let shell = WinShell(app.clone());
    let state = app.state::<Background>();
    if shell.has_window()
        || state.lifecycle.leaving()
        || state.activity.cleaning()
        // Nothing is marked: what is still low is notified by the first check after the game.
        || game_watch::quiet(app)
    {
        return;
    }
    let readings = read_drives(drives, provider, &shell.settings().low_space);
    if !readings.iter().any(|d| d.low) {
        return;
    }
    let now = Utc::now().timestamp();
    let pending = {
        let mut store = state.store.lock().map(|s| s.clone()).unwrap_or_default();
        due(&readings, &mut store, now)
    };
    if pending.is_empty() {
        return;
    }
    let to_show = state.update_store(|store| due(&pending, store, now));
    let estimates = state.estimates.get();
    for drive in to_show {
        let found = estimates
            .by_drive
            .get(&drive.root)
            .copied()
            .unwrap_or_default();
        let token = state.quick_tokens.issue();
        toasts::show(&toasts::low_space(&drive, found, &token));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::model::FileSystemType;
    use crate::settings::SpaceThreshold;

    const GIB: u64 = 1024 * 1024 * 1024;

    struct Space(HashMap<&'static str, (u64, u64)>);

    impl DiskSpaceProvider for Space {
        fn query_space(&self, root: &str) -> Option<(u64, u64)> {
            self.0.get(root).copied()
        }
    }

    fn info(root: &str, kind: DriveKind) -> DriveInfo {
        DriveInfo {
            root_path: root.to_string(),
            label: String::new(),
            kind,
            fs_type: FileSystemType::Ntfs,
            fs_name: "NTFS".to_string(),
            total_bytes: 0,
            free_bytes: 0,
            used_bytes: 0,
            volume_serial: 1,
            available: true,
        }
    }

    fn read(free_c: u64, settings: &LowSpaceSettings) -> Vec<TrayDrive> {
        let space = Space(HashMap::from([
            (r"C:\", (1000 * GIB, free_c)),
            (r"D:\", (1000 * GIB, 900 * GIB)),
            (r"E:\", (1000 * GIB, GIB)),
        ]));
        read_drives(
            &[
                info(r"C:\", DriveKind::Fixed),
                info(r"D:\", DriveKind::Fixed),
                info(r"E:\", DriveKind::Removable),
            ],
            &space,
            settings,
        )
    }

    fn roots(drives: &[TrayDrive]) -> Vec<&str> {
        drives.iter().map(|d| d.root.as_str()).collect()
    }

    #[test]
    fn only_fixed_drives_below_their_limit_are_notified() {
        let settings = LowSpaceSettings::default();
        let drives = read(50 * GIB, &settings);
        assert_eq!(roots(&drives), [r"C:\", r"D:\"]);
        let mut store = Store::default();
        assert_eq!(roots(&due(&drives, &mut store, 1000)), [r"C:\"]);
    }

    #[test]
    fn each_drive_can_have_its_own_limit_or_none() {
        let mut settings = LowSpaceSettings::default();
        settings.drives.insert(
            r"C:\".to_string(),
            SpaceThreshold {
                enabled: true,
                percent: 2,
                gb: 1,
            },
        );
        assert!(!read(50 * GIB, &settings)[0].low);
        assert!(read(10 * GIB, &settings)[0].low);
        settings.general.enabled = false;
        assert!(!read(10 * GIB, &settings)[0].low);
    }

    #[test]
    fn it_insists_after_a_day_or_after_dropping_another_step() {
        let settings = LowSpaceSettings::default();
        let mut store = Store::default();
        let mut at = |free_gb: u64, now: i64| {
            !due(&read(free_gb * GIB, &settings), &mut store, now).is_empty()
        };
        assert!(at(90, 1000));
        assert!(!at(80, 1060));
        assert!(at(40, 1120), "bajó de 9 % a 4 %");
        assert!(!at(39, 1180));
        assert!(!at(900, 2000), "con espacio no avisa");
        assert!(!at(39, 1120 + 23 * 3600));
        assert!(at(39, 1120 + 24 * 3600));
    }
}
