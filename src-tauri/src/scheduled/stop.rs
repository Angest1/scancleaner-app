//! When an unattended run must not start or must stop: duration limit, end of idleness, battery.

use std::time::{Duration, Instant};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

use crate::deletion::stop_signal;

use super::profile::Conditions;

/// Time kept to finish cleanly before the Task Scheduler ends the process.
const MAX_MARGIN: Duration = Duration::from_secs(120);

pub trait RuntimeProbe: Send + Sync {
    /// Seconds since the last keyboard or mouse input; `None` if unknown.
    fn idle_secs(&self) -> Option<u64>;
    /// `None` if unknown.
    fn on_battery(&self) -> Option<bool>;
    fn elapsed(&self) -> Duration;
    fn sleep(&self, d: Duration);
    /// The app is leaving and the user asked to stop after the current item.
    fn stop_requested(&self) -> bool {
        false
    }
}

pub struct WinProbe {
    started: Instant,
}

impl Default for WinProbe {
    fn default() -> Self {
        Self {
            started: Instant::now(),
        }
    }
}

impl RuntimeProbe for WinProbe {
    fn idle_secs(&self) -> Option<u64> {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        unsafe { GetLastInputInfo(&mut info) }.as_bool().then(|| {
            let now = unsafe { GetTickCount() };
            u64::from(now.wrapping_sub(info.dwTime)) / 1000
        })
    }

    fn on_battery(&self) -> Option<bool> {
        let mut st = SYSTEM_POWER_STATUS::default();
        unsafe { GetSystemPowerStatus(&mut st) }.ok()?;
        match st.ACLineStatus {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        }
    }

    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }

    fn stop_requested(&self) -> bool {
        stop_signal::requested()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    TimeLimit,
    IdleEnded,
    Battery,
    AppExit,
}

impl StopReason {
    pub fn message(self) -> &'static str {
        match self {
            Self::TimeLimit => "Se alcanzó el límite de duración.",
            Self::IdleEnded => "El equipo volvió a usarse.",
            Self::Battery => "El equipo pasó a batería.",
            Self::AppExit => "Se detuvo al salir de la app.",
        }
    }
}

pub struct StopGuard<'a> {
    cond: &'a Conditions,
    probe: &'a dyn RuntimeProbe,
    /// "Run now" ignores idleness and power, never the duration limit.
    attended: bool,
}

impl<'a> StopGuard<'a> {
    pub fn new(cond: &'a Conditions, probe: &'a dyn RuntimeProbe, attended: bool) -> Self {
        Self {
            cond,
            probe,
            attended,
        }
    }

    fn limit(&self) -> Duration {
        let limit = Duration::from_secs(u64::from(self.cond.limite_min) * 60);
        limit - MAX_MARGIN.min(limit / 10)
    }

    /// Waits until the idle time of the profile is reached. The Task Scheduler applies its own
    /// idle definition and ignores the configured minutes on recent Windows versions.
    /// TODO: verificar en Windows 11 qué minutos de inactividad aplica realmente.
    pub fn wait_until_ready(&self) -> Result<(), StopReason> {
        if self.attended {
            return Ok(());
        }
        if self.cond.solo_con_corriente && self.probe.on_battery() == Some(true) {
            return Err(StopReason::Battery);
        }
        if !self.cond.solo_inactivo {
            return Ok(());
        }
        let wanted = u64::from(self.cond.inactivo_min) * 60;
        let Some(mut last) = self.probe.idle_secs() else {
            return Ok(());
        };
        while last < wanted {
            if let Some(reason) = self.check() {
                return Err(reason);
            }
            self.probe
                .sleep(Duration::from_secs((wanted - last).min(30)));
            match self.probe.idle_secs() {
                Some(now) if now < last => return Err(StopReason::IdleEnded),
                Some(now) => last = now,
                None => return Ok(()),
            }
        }
        Ok(())
    }

    /// Called between items, so the current one always finishes.
    pub fn check(&self) -> Option<StopReason> {
        if self.probe.stop_requested() {
            return Some(StopReason::AppExit);
        }
        if self.probe.elapsed() >= self.limit() {
            return Some(StopReason::TimeLimit);
        }
        if self.attended {
            return None;
        }
        if self.cond.detener_en_bateria && self.probe.on_battery() == Some(true) {
            return Some(StopReason::Battery);
        }
        None
    }

    /// Same, plus the end of idleness (only meaningful once the run has started).
    pub fn check_running(&self) -> Option<StopReason> {
        if let Some(reason) = self.check() {
            return Some(reason);
        }
        let must_be_idle =
            !self.attended && self.cond.solo_inactivo && self.cond.detener_fin_inactividad;
        // The run starts at `inactivo_min`; input resets the counter to zero.
        let wanted = u64::from(self.cond.inactivo_min) * 60;
        if must_be_idle && self.probe.idle_secs().is_some_and(|s| s < wanted) {
            return Some(StopReason::IdleEnded);
        }
        None
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Probe driven by the test: values change each time the run asks.
    pub struct FakeProbe {
        pub idle: Mutex<Vec<u64>>,
        pub battery: Mutex<bool>,
        pub elapsed: Mutex<Vec<u64>>,
        pub stop: Mutex<bool>,
    }

    impl FakeProbe {
        pub fn idle_forever() -> Self {
            Self {
                idle: Mutex::new(vec![999_999]),
                battery: Mutex::new(false),
                elapsed: Mutex::new(vec![0]),
                stop: Mutex::new(false),
            }
        }
    }

    fn next(list: &Mutex<Vec<u64>>) -> u64 {
        let mut g = list.lock().unwrap();
        if g.len() > 1 {
            g.remove(0)
        } else {
            g[0]
        }
    }

    impl RuntimeProbe for FakeProbe {
        fn idle_secs(&self) -> Option<u64> {
            Some(next(&self.idle))
        }
        fn on_battery(&self) -> Option<bool> {
            Some(*self.battery.lock().unwrap())
        }
        fn elapsed(&self) -> Duration {
            Duration::from_secs(next(&self.elapsed))
        }
        fn sleep(&self, _: Duration) {}
        fn stop_requested(&self) -> bool {
            *self.stop.lock().unwrap()
        }
    }

    #[test]
    fn waits_for_the_configured_idle_time() {
        let cond = Conditions::default();
        let probe = FakeProbe::idle_forever();
        *probe.idle.lock().unwrap() = vec![240, 420, 600];
        assert_eq!(
            StopGuard::new(&cond, &probe, false).wait_until_ready(),
            Ok(())
        );
        *probe.idle.lock().unwrap() = vec![240, 3];
        assert_eq!(
            StopGuard::new(&cond, &probe, false).wait_until_ready(),
            Err(StopReason::IdleEnded)
        );
    }

    #[test]
    fn stops_before_the_limit_on_battery_and_when_idleness_ends() {
        let cond = Conditions::default();
        let probe = FakeProbe::idle_forever();
        let guard = StopGuard::new(&cond, &probe, false);
        assert_eq!(guard.check_running(), None);
        *probe.elapsed.lock().unwrap() = vec![59 * 60];
        assert_eq!(guard.check_running(), Some(StopReason::TimeLimit));
        *probe.elapsed.lock().unwrap() = vec![0];
        *probe.battery.lock().unwrap() = true;
        assert_eq!(guard.check_running(), Some(StopReason::Battery));
        *probe.battery.lock().unwrap() = false;
        *probe.idle.lock().unwrap() = vec![1];
        assert_eq!(guard.check_running(), Some(StopReason::IdleEnded));
    }

    #[test]
    fn options_off_do_not_stop_the_run() {
        let cond = Conditions {
            solo_con_corriente: false,
            detener_en_bateria: false,
            detener_fin_inactividad: false,
            ..Conditions::default()
        };
        let probe = FakeProbe::idle_forever();
        *probe.battery.lock().unwrap() = true;
        let guard = StopGuard::new(&cond, &probe, false);
        assert_eq!(guard.wait_until_ready(), Ok(()));
        *probe.idle.lock().unwrap() = vec![1];
        assert_eq!(guard.check_running(), None);
    }

    #[test]
    fn leaving_the_app_stops_any_run_between_items() {
        let cond = Conditions::default();
        let probe = FakeProbe::idle_forever();
        for attended in [false, true] {
            *probe.stop.lock().unwrap() = false;
            let guard = StopGuard::new(&cond, &probe, attended);
            assert_eq!(guard.check_running(), None);
            *probe.stop.lock().unwrap() = true;
            assert_eq!(guard.check_running(), Some(StopReason::AppExit));
        }
    }

    #[test]
    fn run_now_keeps_only_the_duration_limit() {
        let cond = Conditions::default();
        let probe = FakeProbe::idle_forever();
        *probe.battery.lock().unwrap() = true;
        *probe.idle.lock().unwrap() = vec![0];
        let guard = StopGuard::new(&cond, &probe, true);
        assert_eq!(guard.wait_until_ready(), Ok(()));
        assert_eq!(guard.check_running(), None);
        *probe.elapsed.lock().unwrap() = vec![3600];
        assert_eq!(guard.check_running(), Some(StopReason::TimeLimit));
    }
}
