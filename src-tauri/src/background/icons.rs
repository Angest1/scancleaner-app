//! Tray icons: every state for dark and light taskbars, at the size the taskbar asks for.

use windows::core::{w, PCWSTR};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SM_CXSMICON};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IconKind {
    #[default]
    Normal,
    Working,
    Alert,
}

/// `light`: light taskbar, so dark ink.
pub fn ico(kind: IconKind, light: bool) -> &'static [u8] {
    match (kind, light) {
        (IconKind::Normal, false) => include_bytes!("../../icons/tray/normal-oscuro.ico"),
        (IconKind::Normal, true) => include_bytes!("../../icons/tray/normal-claro.ico"),
        (IconKind::Working, false) => include_bytes!("../../icons/tray/trabajando-oscuro.ico"),
        (IconKind::Working, true) => include_bytes!("../../icons/tray/trabajando-claro.ico"),
        (IconKind::Alert, false) => include_bytes!("../../icons/tray/alerta-oscuro.ico"),
        (IconKind::Alert, true) => include_bytes!("../../icons/tray/alerta-claro.ico"),
    }
}

/// The smallest image of at least `size` pixels, or the largest one, as RGBA. Reads the 32-bit
/// images `scripts/gen-tray-icons.mjs` writes.
pub fn frame(ico: &[u8], size: u32) -> Option<(Vec<u8>, u32)> {
    let u16_at = |o: usize| Some(u16::from_le_bytes(ico.get(o..o + 2)?.try_into().ok()?));
    let u32_at = |o: usize| Some(u32::from_le_bytes(ico.get(o..o + 4)?.try_into().ok()?));
    let count = usize::from(u16_at(4)?);
    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let entry = 6 + i * 16;
        let width = match *ico.get(entry)? {
            0 => 256,
            w => u32::from(w),
        };
        frames.push((width, u32_at(entry + 12)? as usize));
    }
    frames.sort_unstable();
    let (width, offset) = *frames
        .iter()
        .find(|(w, _)| *w >= size)
        .or_else(|| frames.last())?;
    if u16_at(offset + 14)? != 32 {
        return None;
    }
    let pixels = offset + u32_at(offset)? as usize;
    let row = width as usize * 4;
    let mut rgba = Vec::with_capacity(row * width as usize);
    // Rows are stored bottom up, as BGRA.
    for y in (0..width as usize).rev() {
        let start = pixels + y * row;
        for px in ico.get(start..start + row)?.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    }
    Some((rgba, width))
}

/// The taskbar, which has its own theme: `SystemUsesLightTheme`.
pub fn taskbar_is_light() -> bool {
    let mut value = 0u32;
    let mut len = std::mem::size_of::<u32>() as u32;
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut len),
        )
    };
    res.is_ok() && value != 0
}

/// Small icon size at the scale of the taskbar's monitor.
pub fn taskbar_icon_size() -> u32 {
    unsafe {
        let dpi = match FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            Ok(hwnd) if !hwnd.0.is_null() => GetDpiForWindow(hwnd),
            _ => 0,
        };
        let dpi = if dpi == 0 { GetDpiForSystem() } else { dpi };
        GetSystemMetricsForDpi(SM_CXSMICON, dpi).max(16) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [IconKind; 3] = [IconKind::Normal, IconKind::Working, IconKind::Alert];

    #[test]
    fn every_icon_has_the_sizes_the_taskbar_uses() {
        for kind in KINDS {
            for light in [false, true] {
                for size in [16, 20, 24, 32, 48] {
                    let (rgba, width) = frame(ico(kind, light), size).expect("falta un tamaño");
                    assert_eq!(width, size, "{kind:?}");
                    assert_eq!(rgba.len(), (size * size * 4) as usize);
                    assert!(rgba.chunks(4).any(|p| p[3] > 0), "{kind:?} vacío");
                    assert!(rgba.chunks(4).any(|p| p[3] == 0), "{kind:?} sin fondo");
                }
            }
        }
    }

    #[test]
    fn unusual_sizes_use_the_next_one_and_huge_ones_the_largest() {
        let bytes = ico(IconKind::Normal, false);
        assert_eq!(frame(bytes, 17).unwrap().1, 20);
        assert_eq!(frame(bytes, 500).unwrap().1, 64);
        assert!(frame(&bytes[..20], 16).is_none());
    }

    #[test]
    fn states_and_themes_look_different() {
        let mut seen = std::collections::HashSet::new();
        for kind in KINDS {
            for light in [false, true] {
                assert!(seen.insert(frame(ico(kind, light), 16).unwrap().0));
            }
        }
    }
}
