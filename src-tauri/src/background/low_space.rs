//! When a drive is low on space and when to say so again.

use crate::settings::SpaceThreshold;

const GIB: u64 = 1024 * 1024 * 1024;
const REPEAT_SECS: i64 = 24 * 3600;
/// Going down this much (in points of the drive) notifies again before the day is over.
const STEP_PERCENT: f64 = 5.0;

/// The larger of both limits. A drive smaller than the size limit only uses the percentage: it
/// would otherwise always be "low".
pub fn limit_bytes(total: u64, t: &SpaceThreshold) -> u64 {
    let by_percent = (u128::from(total) * u128::from(t.percent) / 100) as u64;
    let by_size = u64::from(t.gb).saturating_mul(GIB);
    if by_size >= total {
        by_percent
    } else {
        by_percent.max(by_size)
    }
}

pub fn is_low(total: u64, free: u64, t: &SpaceThreshold) -> bool {
    t.enabled && total > 0 && free < limit_bytes(total, t)
}

pub fn free_percent(total: u64, free: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        free as f64 * 100.0 / total as f64
    }
}

/// Last alert of a drive.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AlertMark {
    pub at: i64,
    pub percent: f64,
}

/// Once per drive and day, unless it keeps going down.
pub fn should_notify(last: Option<&AlertMark>, now: i64, percent: f64) -> bool {
    match last {
        None => true,
        Some(m) => {
            // A clock set back must not silence the alerts.
            now < m.at || now - m.at >= REPEAT_SECS || percent <= m.percent - STEP_PERCENT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_the_larger_of_both() {
        let t = SpaceThreshold::default();
        assert_eq!(limit_bytes(1000 * GIB, &t), 100 * GIB);
        assert_eq!(limit_bytes(100 * GIB, &t), 20 * GIB);
        assert_eq!(limit_bytes(16 * GIB, &t), 16 * GIB / 10);
    }

    #[test]
    fn a_drive_is_low_below_the_limit_and_only_if_enabled() {
        let t = SpaceThreshold::default();
        assert!(is_low(1000 * GIB, 100 * GIB - 1, &t));
        assert!(!is_low(1000 * GIB, 100 * GIB, &t));
        assert!(!is_low(0, 0, &t));
        let off = SpaceThreshold {
            enabled: false,
            ..t
        };
        assert!(!is_low(1000 * GIB, 0, &off));
    }

    #[test]
    fn one_alert_per_day_unless_it_drops_another_step() {
        let mark = AlertMark {
            at: 1_000_000,
            percent: 9.0,
        };
        let soon = mark.at + 3600;
        assert!(should_notify(None, soon, 9.0));
        assert!(!should_notify(Some(&mark), soon, 8.5));
        assert!(!should_notify(Some(&mark), soon, 4.1));
        assert!(should_notify(Some(&mark), soon, 4.0));
        assert!(!should_notify(Some(&mark), mark.at + REPEAT_SECS - 1, 8.5));
        assert!(should_notify(Some(&mark), mark.at + REPEAT_SECS, 8.5));
        assert!(should_notify(Some(&mark), mark.at - 10, 9.0));
    }
}
