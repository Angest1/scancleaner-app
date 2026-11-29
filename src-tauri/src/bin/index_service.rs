//! Privileged read-only index service. Built on its own, without the desktop app:
//! `pnpm build:service`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "gui")]
compile_error!("the index service must be built with --no-default-features");

use scancleaner_lib::service::windows_service::{
    parse_service_args, restrict_library_search, run_windows_service,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = restrict_library_search()
        .and_then(|()| parse_service_args(&args))
        .and_then(run_windows_service);
    if outcome.is_err() {
        std::process::exit(1);
    }
}
