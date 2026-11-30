use windows::core::PWSTR;
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

/// Display languages of Windows for this user, most preferred first (`es-CL`).
pub fn preferred_languages() -> Vec<String> {
    let (mut count, mut len) = (0u32, 0u32);
    let size = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, PWSTR::null(), &mut len)
    };
    if size.is_err() {
        return Vec::new();
    }
    let mut buf = vec![0u16; len as usize];
    let read = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };
    if read.is_err() {
        return Vec::new();
    }
    buf.split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}
