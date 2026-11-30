//! Scheduled cleanup: opt-in profiles run in the background by the Windows Task Scheduler.
//! Compiled only into the desktop app (`gui`), so the read-only index service cannot reach it.

pub mod activation;
pub mod cli;
pub mod delegate;
pub mod elevated;
pub mod evaluate;
pub mod history;
pub mod profile;
pub mod recycle;
pub mod retry;
pub mod rules;
pub mod runner;
pub mod session;
pub mod stop;
pub mod tasks;
pub mod tasks_com;
pub mod toast;

/// Task Scheduler folder that holds every task of the app.
pub const TASK_FOLDER: &str = "ScanCleaner";
