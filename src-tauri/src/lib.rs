pub mod apps;
#[cfg(feature = "gui")]
pub mod background;
#[cfg(feature = "gui")]
pub mod browsers;
pub mod categorizer;
pub mod cleaner;
#[cfg(feature = "gui")]
pub mod cli;
#[cfg(feature = "gui")]
pub mod commands;
#[cfg(feature = "gui")]
pub mod community;
pub mod deletion;
#[cfg(feature = "gui")]
mod desktop;
pub mod dev_cleaner;
pub mod diagnostics;
#[cfg(feature = "gui")]
pub mod downloads;
pub mod duplicates;
pub mod elevation;
pub mod empties;
pub mod export;
#[cfg(feature = "gui")]
pub mod gaming;
pub mod history;
pub mod i18n;
pub mod index;
pub mod native_tools;
pub mod preview;
pub mod protection;
pub mod reconcile;
pub mod scanner;
#[cfg(feature = "gui")]
pub mod scheduled;
pub mod search;
pub mod service;
pub mod settings;
pub mod startup;
#[cfg(feature = "gui")]
pub mod state;
pub mod storage;
pub mod system_files;

#[cfg(all(test, target_os = "windows", target_env = "gnu"))]
#[link(name = "testmanifest", kind = "static", modifiers = "+whole-archive")]
extern "C" {}

#[cfg(feature = "gui")]
pub use desktop::run;
