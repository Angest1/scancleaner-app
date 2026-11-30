//! Audit trail in the Windows Application event log: standard users cannot edit its records.

use crate::i18n::{resolve_in, BASE};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::System::EventLog::{
    DeregisterEventSource, RegisterEventSourceW, ReportEventW, EVENTLOG_ERROR_TYPE,
    EVENTLOG_INFORMATION_TYPE, EVENTLOG_WARNING_TYPE,
};

use super::protocol::SERVICE_NAME;
use super::security::wide;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// Removes control characters and bounds the length: one record per call, no forged lines.
pub fn sanitize(message: &str) -> String {
    message
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(512)
        .collect()
}

pub fn report(severity: Severity, message: &str) {
    let source_w = wide(SERVICE_NAME);
    let text_w = wide(&sanitize(&resolve_in(BASE, message)));
    let (kind, id) = match severity {
        Severity::Info => (EVENTLOG_INFORMATION_TYPE, 1),
        Severity::Warning => (EVENTLOG_WARNING_TYPE, 2),
        Severity::Error => (EVENTLOG_ERROR_TYPE, 3),
    };
    unsafe {
        if let Ok(source) = RegisterEventSourceW(PCWSTR::null(), PCWSTR(source_w.as_ptr())) {
            let strings = [PCWSTR(text_w.as_ptr())];
            let _ = ReportEventW(source, kind, 0, id, None, 0, Some(&strings), None);
            let _ = DeregisterEventSource(source);
        }
    }
}

/// Caps how many records a noisy client can cause.
pub struct RateLimiter {
    max: u32,
    window: Duration,
    state: Mutex<(Instant, u32)>,
}

impl RateLimiter {
    pub fn new(max: u32, window: Duration) -> Self {
        Self {
            max,
            window,
            state: Mutex::new((Instant::now(), 0)),
        }
    }

    pub fn allow(&self) -> bool {
        let Ok(mut st) = self.state.lock() else {
            return false;
        };
        if st.0.elapsed() >= self.window {
            *st = (Instant::now(), 0);
        }
        st.1 += 1;
        st.1 <= self.max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_stay_on_one_bounded_line() {
        assert_eq!(sanitize("a\r\nb\tc"), "a  b c");
        assert_eq!(sanitize(&"x".repeat(2000)).len(), 512);
    }

    #[test]
    fn rate_limiter_blocks_floods_and_recovers() {
        let rl = RateLimiter::new(2, Duration::from_millis(60));
        assert!(rl.allow() && rl.allow());
        assert!(!rl.allow());
        std::thread::sleep(Duration::from_millis(80));
        assert!(rl.allow());
    }
}
