//! Numbers, sizes and dates as Windows writes them in each language.

use chrono::{DateTime, Datelike, Local, Timelike};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx, DATE_SHORTDATE, LOCALE_SDECIMAL,
    LOCALE_STHOUSAND, TIME_NOSECONDS,
};

fn separator(lang: &str, kind: u32, default: &str) -> String {
    let mut buf = [0u16; 8];
    let len = unsafe { GetLocaleInfoEx(&HSTRING::from(lang), kind, Some(&mut buf)) };
    if len > 1 {
        String::from_utf16_lossy(&buf[..len as usize - 1])
    } else {
        default.to_string()
    }
}

pub fn format_number(lang: &str, value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let sep = separator(lang, LOCALE_STHOUSAND, ",");
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(&sep);
        }
        out.push(d);
    }
    if value < 0 {
        out.insert(0, '-');
    }
    out
}

pub fn format_bytes(lang: &str, bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let digits = usize::from(unit > 0 && value < 100.0);
    let number = format!("{value:.digits$}").replace('.', &separator(lang, LOCALE_SDECIMAL, "."));
    format!("{number} {}", UNITS[unit])
}

/// Short date and time.
pub fn format_date_time(lang: &str, at: DateTime<Local>) -> String {
    let st = SYSTEMTIME {
        wYear: at.year() as u16,
        wMonth: at.month() as u16,
        wDay: at.day() as u16,
        wHour: at.hour() as u16,
        wMinute: at.minute() as u16,
        ..SYSTEMTIME::default()
    };
    let locale = HSTRING::from(lang);
    let none = PCWSTR::null();
    let (mut date, mut time) = ([0u16; 80], [0u16; 80]);
    let (d, t) = unsafe {
        (
            GetDateFormatEx(
                &locale,
                DATE_SHORTDATE,
                Some(&st),
                none,
                Some(&mut date),
                none,
            ),
            GetTimeFormatEx(&locale, TIME_NOSECONDS, Some(&st), none, Some(&mut time)),
        )
    };
    if d < 2 || t < 2 {
        return at.format("%Y-%m-%d %H:%M").to_string();
    }
    format!(
        "{} {}",
        String::from_utf16_lossy(&date[..d as usize - 1]),
        String::from_utf16_lossy(&time[..t as usize - 1])
    )
}
