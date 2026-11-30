//! The icon in the notification area. `tray-icon` adds it again when the Explorer restarts.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread::Thread;
use std::time::{Duration, Instant, SystemTime};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Listener, Manager, Wry};

use crate::deletion::queue::DeletionJobPhase;
use crate::diagnostics;
use crate::reconcile::triggers::WinDiskSpaceProvider;
use crate::scanner::drives::list_drives;
use crate::scheduled::profile::{config_path, ScheduledConfig};
use crate::scheduled::runner::RunOutcome;
use crate::scheduled::session::ScheduledState;
use crate::scheduled::tasks::TaskBackend;
use crate::scheduled::tasks_com::ComTaskBackend;
use crate::state::AppState;

use super::icons::{frame, ico, taskbar_icon_size, taskbar_is_light, IconKind};
use super::lifecycle::Shell;
use super::shell::WinShell;
use super::tray_model::{self as model, same_shape, Entry, Schedule, Snapshot, TrayDrive, Work};
use super::{
    alerts, open_page, quick_clean, schedule, show_window, transition, tray_owner, Background,
};

const TRAY_ID: &str = "main";
const TICK: Duration = Duration::from_secs(2);
const DRIVES_EVERY: Duration = Duration::from_secs(30);
const SCHEDULE_EVERY: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct TrayState {
    installed: AtomicBool,
    removed: AtomicBool,
    /// Wakes the thread that refreshes the icon.
    ticker: Mutex<Option<Thread>>,
    schedule_stale: AtomicBool,
    items: Mutex<Vec<(String, MenuItem<Wry>)>>,
}

pub fn available(app: &AppHandle) -> bool {
    let tray = &app.state::<Background>().tray;
    tray.installed.load(Ordering::SeqCst) && !tray.removed.load(Ordering::SeqCst)
}

/// Hiding it is not enough: see [`tray_owner`].
pub fn remove(app: &AppHandle) {
    app.state::<Background>()
        .tray
        .removed
        .store(true, Ordering::SeqCst);
    tray_owner::release();
}

/// Also after a change of language: the next pass writes every text again.
pub fn refresh(app: &AppHandle) {
    let state = app.state::<Background>();
    let tray = &state.tray;
    tray.schedule_stale.store(true, Ordering::SeqCst);
    if let Ok(t) = tray.ticker.lock() {
        if let Some(t) = t.as_ref() {
            t.unpark();
        }
    };
}

pub fn install(app: &AppHandle) {
    tray_owner::sweep_orphans();
    let first = Snapshot::default();
    let built = build_menu(app, &first.menu()).and_then(|menu| {
        let mut builder = TrayIconBuilder::with_id(TRAY_ID)
            .tooltip(first.tooltip())
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, ev| on_menu(app, ev.id.as_ref()))
            .on_tray_icon_event(|tray, ev| match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => show_window(tray.app_handle()),
                _ => {}
            });
        if let Some(icon) = image(IconKind::Normal, taskbar_is_light(), taskbar_icon_size()) {
            builder = builder.icon(icon);
        }
        builder.build(app)
    });
    match built {
        Ok(icon) => {
            match icon.with_inner_tray_icon(|i| i.window_handle() as isize) {
                Ok(window) => tray_owner::claim(window),
                Err(e) => diagnostics::log_warn(&format!("Icon window: {e}")),
            }
            app.state::<Background>()
                .tray
                .installed
                .store(true, Ordering::SeqCst);
        }
        Err(e) => diagnostics::log_error(&format!("Tray icon not available: {e}")),
    }
    for event in ["scheduled-run-finished", "scheduled-config-changed"] {
        let handle = app.clone();
        app.listen_any(event, move |_| {
            handle.state::<Background>().estimates.invalidate();
            refresh(&handle);
        });
    }
}

fn image(kind: IconKind, light: bool, size: u32) -> Option<Image<'static>> {
    let (rgba, width) = frame(ico(kind, light), size)?;
    Some(Image::new_owned(rgba, width, width))
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        model::OPEN => show_window(app),
        model::QUICK_CLEAN => quick_clean::request(app),
        model::REVIEW => open_page(app, "dev_cleaner"),
        model::SETTINGS => open_page(app, "settings"),
        model::QUIT => transition(app, |lc, shell| lc.request_quit(shell)),
        model::PAUSE => toggle_pause(app),
        _ => {}
    }
}

fn toggle_pause(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("pause-scheduled".to_string())
        .spawn(move || {
            let state = app.state::<ScheduledState>();
            let result = {
                let _guard = state.config_lock.lock();
                ScheduledConfig::load().and_then(|c| {
                    let paused = schedule::describe(&c, &[]) == Schedule::Paused;
                    schedule::set_paused_all(&config_path(), &ComTaskBackend, !paused)
                })
            };
            if let Err(e) = result {
                diagnostics::log_warn(&format!("Pause scheduled cleanups: {e}"));
                super::toasts::show(&super::toasts::notice("[[tray.pauseFailed]]", &e));
            }
            let _ = app.emit("scheduled-config-changed", ());
        });
}

fn build_menu(app: &AppHandle, entries: &[Entry]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    let mut items = Vec::new();
    for e in entries {
        match e {
            Entry::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
            Entry::Item { id, text, enabled } => {
                let item = MenuItem::with_id(app, id, text, *enabled, None::<&str>)?;
                menu.append(&item)?;
                items.push((id.clone(), item));
            }
        }
    }
    if let Ok(mut current) = app.state::<Background>().tray.items.lock() {
        *current = items;
    }
    Ok(menu)
}

/// Changes texts in place when it can: replacing the menu would close it under the mouse.
fn apply_menu(app: &AppHandle, old: &[Entry], new: &[Entry]) -> tauri::Result<()> {
    if old == new {
        return Ok(());
    }
    if !same_shape(old, new) {
        let menu = build_menu(app, new)?;
        if let Some(tray) = app.tray_by_id(TRAY_ID) {
            tray.set_menu(Some(menu))?;
        }
        return Ok(());
    }
    let items = app
        .state::<Background>()
        .tray
        .items
        .lock()
        .map(|i| i.clone())
        .unwrap_or_default();
    for (a, b) in old.iter().zip(new) {
        let Entry::Item { id, text, enabled } = b else {
            continue;
        };
        if a != b {
            if let Some((_, item)) = items.iter().find(|(i, _)| i == id) {
                item.set_text(text)?;
                item.set_enabled(*enabled)?;
            }
        }
    }
    Ok(())
}

/// What is slow to ask and changes little.
#[derive(Default)]
struct Cache {
    drives: Vec<TrayDrive>,
    drives_at: Option<Instant>,
    schedule: Schedule,
    last_run_failed: bool,
    schedule_at: Option<Instant>,
    config_modified: Option<SystemTime>,
}

fn older(at: Option<Instant>, than: Duration) -> bool {
    at.is_none_or(|t| t.elapsed() >= than)
}

impl Cache {
    fn update(&mut self, app: &AppHandle) {
        let shell = WinShell(app.clone());
        let state = app.state::<Background>();
        let tray = &state.tray;
        if older(self.drives_at, DRIVES_EVERY) {
            self.drives_at = Some(Instant::now());
            self.drives = alerts::read_drives(
                &list_drives(false),
                &WinDiskSpaceProvider,
                &shell.settings().low_space,
            );
        }
        let modified = std::fs::metadata(config_path())
            .and_then(|m| m.modified())
            .ok();
        if tray.schedule_stale.swap(false, Ordering::SeqCst)
            || modified != self.config_modified
            || older(self.schedule_at, SCHEDULE_EVERY)
        {
            self.schedule_at = Some(Instant::now());
            self.config_modified = modified;
            self.drives_at = None;
            let config = ScheduledConfig::load().unwrap_or_default();
            let registered = if config.enabled {
                ComTaskBackend.list().unwrap_or_default()
            } else {
                Vec::new()
            };
            self.schedule = schedule::describe(&config, &registered);
            self.last_run_failed = crate::commands::scheduled::all_runs()
                .into_iter()
                .max_by(|a, b| a.started_at.cmp(&b.started_at))
                .is_some_and(|r| matches!(r.outcome, RunOutcome::Error | RunOutcome::Interrumpida));
        }
    }
}

fn work(app: &AppHandle) -> Work {
    let background = app.state::<Background>();
    let state = app.state::<AppState>();
    if background.activity.cleaning() {
        return Work::Cleaning(background.activity.percent());
    }
    let (mut done, mut total) = (0, 0);
    for job in state.deletion_jobs.list_jobs() {
        if matches!(
            job.phase,
            DeletionJobPhase::Queued
                | DeletionJobPhase::Staging
                | DeletionJobPhase::DeletingBackground
        ) {
            done += job.completed_items + job.failed_items;
            total += job.total_items;
        }
    }
    if let Some(percent) = (done.min(total) * 100).checked_div(total) {
        return Work::Cleaning(Some(percent as u8));
    }
    let syncing = state.sync_status.lock().is_ok_and(|s| s.syncing);
    if background.index.is_loading() || (syncing && !background.index.suspended()) {
        Work::Syncing
    } else {
        Work::Idle
    }
}

fn snapshot(app: &AppHandle, cache: &Cache) -> Snapshot {
    let background = app.state::<Background>();
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    Snapshot {
        lang: crate::i18n::current(),
        drives: cache.drives.clone(),
        system_root: format!("{system}\\"),
        work: work(app),
        last_run_failed: cache.last_run_failed,
        review_bytes: background.estimates.get().total.review,
        schedule: cache.schedule.clone(),
        leaving: background.lifecycle.leaving(),
    }
}

/// Keeps tooltip, menu and icon up to date. Reads state only: it never starts a cleanup.
pub fn start_ticker(app: &AppHandle) {
    if !available(app) {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("tray".to_string())
        .spawn(move || {
            if let Ok(mut t) = app.state::<Background>().tray.ticker.lock() {
                *t = Some(std::thread::current());
            }
            let mut cache = Cache::default();
            let mut menu = Snapshot::default().menu();
            let mut tip = String::new();
            let mut icon_key = None;
            while available(&app) {
                cache.update(&app);
                alerts::refresh_estimates(&app);
                let now = snapshot(&app, &cache);
                let next = now.menu();
                if apply_menu(&app, &menu, &next).is_ok() {
                    menu = next;
                }
                let key = (now.icon(), taskbar_is_light(), taskbar_icon_size());
                if let Some(tray) = app.tray_by_id(TRAY_ID) {
                    if tip != now.tooltip() {
                        tip = now.tooltip();
                        let _ = tray.set_tooltip(Some(&tip));
                    }
                    if icon_key != Some(key) && available(&app) {
                        icon_key = Some(key);
                        let _ = tray.set_icon(image(key.0, key.1, key.2));
                    }
                }
                std::thread::park_timeout(TICK);
            }
        });
}
