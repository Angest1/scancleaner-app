//! What the settings cards read from Windows. Nothing here changes anything.

use serde::Serialize;
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplaySettingsExW, DEVMODEW, DISPLAY_DEVICEW,
    DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DM_INTERLACED, ENUM_CURRENT_SETTINGS,
    ENUM_DISPLAY_SETTINGS_FLAGS, ENUM_DISPLAY_SETTINGS_MODE,
};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, PowerRegisterForEffectivePowerModeNotifications,
    PowerUnregisterFromEffectivePowerModeNotifications, EFFECTIVE_POWER_MODE,
    EFFECTIVE_POWER_MODE_V2, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::GetTickCount64;

use super::wmi;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub nombre: String,
    /// `nvidia`, `amd`, `intel` or `otro`.
    pub fabricante: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    pub nombre: String,
    pub actual_hz: u32,
    /// Highest one at the current resolution.
    pub maxima_hz: u32,
}

/// Documented values of `EFFECTIVE_POWER_MODE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    BatterySaver,
    BetterBattery,
    Balanced,
    HighPerformance,
    MaxPerformance,
    GameMode,
    Other,
}

impl PowerMode {
    fn from_raw(value: i32) -> Self {
        match value {
            0 => Self::BatterySaver,
            1 => Self::BetterBattery,
            2 => Self::Balanced,
            3 => Self::HighPerformance,
            4 => Self::MaxPerformance,
            5 => Self::GameMode,
            _ => Self::Other,
        }
    }
}

/// Every read can fail: the card then says "desconocido".
pub trait SystemProbe: Send + Sync {
    fn windows_build(&self) -> Option<u32>;
    fn gpus(&self) -> Result<Vec<Gpu>, String>;
    fn displays(&self) -> Result<Vec<Display>, String>;
    fn power_mode(&self) -> Result<PowerMode, String>;
    fn has_battery(&self) -> Option<bool>;
    fn memory_integrity(&self) -> Result<bool, String>;
    /// `InstallState` of `Win32_OptionalFeature`.
    fn vmp_state(&self) -> Result<u32, String>;
    /// Unix seconds of the last real start of Windows.
    fn boot_time(&self) -> i64;
}

pub struct WinProbe;

impl SystemProbe for WinProbe {
    fn windows_build(&self) -> Option<u32> {
        read_string(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
        )?
        .parse()
        .ok()
    }

    fn gpus(&self) -> Result<Vec<Gpu>, String> {
        let mut out: Vec<(u32, Gpu)> = Vec::new();
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| e.message())?;
            for index in 0.. {
                let Ok(adapter) = factory.EnumAdapters1(index) else {
                    break;
                };
                let desc = adapter.GetDesc1().map_err(|e| e.message())?;
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0
                    || out.iter().any(|(id, _)| *id == desc.DeviceId)
                {
                    continue;
                }
                out.push((
                    desc.DeviceId,
                    Gpu {
                        nombre: wide(&desc.Description),
                        fabricante: vendor(desc.VendorId).to_string(),
                    },
                ));
            }
        }
        if out.is_empty() {
            return Err("[[errors.gaming.noAdapters]]".into());
        }
        Ok(out.into_iter().map(|(_, gpu)| gpu).collect())
    }

    fn displays(&self) -> Result<Vec<Display>, String> {
        let mut out = Vec::new();
        for index in 0.. {
            let mut device = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut device, 0) }.as_bool() {
                break;
            }
            if device.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
                continue;
            }
            let current = mode(&device, ENUM_CURRENT_SETTINGS)
                .ok_or_else(|| "[[errors.gaming.noMode]]".to_string())?;
            // 0 and 1 mean "the default of the hardware".
            if current.dmDisplayFrequency <= 1 {
                return Err("[[errors.gaming.noFrequency]]".into());
            }
            let mut best = current.dmDisplayFrequency;
            for number in 0.. {
                let Some(m) = mode(&device, ENUM_DISPLAY_SETTINGS_MODE(number)) else {
                    break;
                };
                let interlaced = unsafe { m.Anonymous2.dmDisplayFlags } & DM_INTERLACED.0 != 0;
                if m.dmPelsWidth == current.dmPelsWidth
                    && m.dmPelsHeight == current.dmPelsHeight
                    && !interlaced
                {
                    best = best.max(m.dmDisplayFrequency);
                }
            }
            out.push(Display {
                nombre: crate::msg!("gaming.settings.display", number = out.len() + 1),
                actual_hz: current.dmDisplayFrequency,
                maxima_hz: best,
            });
        }
        if out.is_empty() {
            return Err("[[errors.gaming.noDisplays]]".into());
        }
        Ok(out)
    }

    fn power_mode(&self) -> Result<PowerMode, String> {
        effective_power_mode().map(PowerMode::from_raw)
    }

    fn has_battery(&self) -> Option<bool> {
        let mut status = SYSTEM_POWER_STATUS::default();
        unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
        match status.BatteryFlag {
            255 => None,
            flag => Some(flag & 128 == 0),
        }
    }

    fn memory_integrity(&self) -> Result<bool, String> {
        wmi::memory_integrity_running()
    }

    fn vmp_state(&self) -> Result<u32, String> {
        wmi::vmp_install_state()
    }

    fn boot_time(&self) -> i64 {
        chrono::Utc::now().timestamp() - (unsafe { GetTickCount64() } / 1000) as i64
    }
}

fn mode(device: &DISPLAY_DEVICEW, number: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut out = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // Without EDS_RAWMODE, only modes the monitor can show.
    unsafe {
        EnumDisplaySettingsExW(
            PCWSTR(device.DeviceName.as_ptr()),
            number,
            &mut out,
            ENUM_DISPLAY_SETTINGS_FLAGS(0),
        )
    }
    .as_bool()
    .then_some(out)
}

fn wide(text: &[u16]) -> String {
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end]).trim().to_string()
}

/// Reads one text value of the registry; this module never writes to it.
pub fn read_string(hive: HKEY, key: PCWSTR, value: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = std::mem::size_of_val(&buf) as u32;
    let res = unsafe {
        RegGetValueW(
            hive,
            key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    res.is_ok().then(|| wide(&buf))
}

fn vendor(id: u32) -> &'static str {
    match id {
        0x10DE => "nvidia",
        0x1002 | 0x1022 => "amd",
        0x8086 => "intel",
        _ => "otro",
    }
}

static POWER_MODE: Mutex<Option<mpsc::Sender<i32>>> = Mutex::new(None);

unsafe extern "system" fn on_power_mode(mode: EFFECTIVE_POWER_MODE, _: *const core::ffi::c_void) {
    if let Ok(guard) = POWER_MODE.lock() {
        if let Some(tx) = guard.as_ref() {
            let _ = tx.send(mode.0);
        }
    }
}

/// Windows calls back with the current mode as soon as it is registered.
fn effective_power_mode() -> Result<i32, String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::channel();
    *POWER_MODE.lock().map_err(|e| e.to_string())? = Some(tx);
    let mut handle = std::ptr::null_mut();
    let registered = unsafe {
        PowerRegisterForEffectivePowerModeNotifications(
            EFFECTIVE_POWER_MODE_V2,
            Some(on_power_mode),
            None,
            &mut handle,
        )
    };
    let value = match registered {
        Ok(()) => {
            let value = rx.recv_timeout(Duration::from_secs(1));
            unsafe {
                let _ = PowerUnregisterFromEffectivePowerModeNotifications(handle);
            }
            value.map_err(|e| e.to_string())
        }
        Err(e) => Err(e.message()),
    };
    if let Ok(mut guard) = POWER_MODE.lock() {
        *guard = None;
    }
    value
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Everything fails until a test says otherwise.
    #[derive(Clone)]
    pub struct FakeProbe {
        pub build: Option<u32>,
        pub gpus: Result<Vec<Gpu>, String>,
        pub displays: Result<Vec<Display>, String>,
        pub power: Result<PowerMode, String>,
        pub battery: Option<bool>,
        pub integrity: Result<bool, String>,
        pub vmp: Result<u32, String>,
        pub boot: i64,
    }

    impl Default for FakeProbe {
        fn default() -> Self {
            let fail = || "no disponible".to_string();
            Self {
                build: Some(19045),
                gpus: Err(fail()),
                displays: Err(fail()),
                power: Err(fail()),
                battery: None,
                integrity: Err(fail()),
                vmp: Err(fail()),
                boot: 0,
            }
        }
    }

    impl SystemProbe for FakeProbe {
        fn windows_build(&self) -> Option<u32> {
            self.build
        }
        fn gpus(&self) -> Result<Vec<Gpu>, String> {
            self.gpus.clone()
        }
        fn displays(&self) -> Result<Vec<Display>, String> {
            self.displays.clone()
        }
        fn power_mode(&self) -> Result<PowerMode, String> {
            self.power.clone()
        }
        fn has_battery(&self) -> Option<bool> {
            self.battery
        }
        fn memory_integrity(&self) -> Result<bool, String> {
            self.integrity.clone()
        }
        fn vmp_state(&self) -> Result<u32, String> {
            self.vmp.clone()
        }
        fn boot_time(&self) -> i64 {
            self.boot
        }
    }

    #[test]
    fn vendors_and_power_modes_map_to_their_documented_values() {
        assert_eq!(vendor(0x10DE), "nvidia");
        assert_eq!(vendor(0x1002), "amd");
        assert_eq!(vendor(0x8086), "intel");
        assert_eq!(vendor(0x1414), "otro");
        assert_eq!(PowerMode::from_raw(4), PowerMode::MaxPerformance);
        assert_eq!(PowerMode::from_raw(6), PowerMode::Other);
    }

    /// Reads the real computer; run by hand with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn manual_real_reads() {
        let p = WinProbe;
        println!("{:?}", p.windows_build());
        println!("{:?}", p.gpus());
        println!("{:?}", p.displays());
        println!("{:?}", p.power_mode());
        println!("{:?}", p.has_battery());
        println!("{:?}", p.memory_integrity());
        println!("{:?}", p.vmp_state());
        println!("{}", p.boot_time());
    }
}
