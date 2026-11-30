//! Elevated task: only `requiresAdmin` rules, only from an executable standard users cannot
//! replace, and with nothing read from files they can write.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FileDispositionInfo, GetFileInformationByHandle, GetFinalPathNameByHandleW,
    SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY, FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES,
    FILE_SHARE_READ, OPEN_EXISTING,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Windows,
    SHGetKnownFolderPath, ShellExecuteExW, KF_FLAG_DEFAULT, SEE_MASK_NOCLOSEPROCESS,
    SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::dev_cleaner::blacklist::validate_dev_target_path;
use crate::dev_cleaner::process::{CommandRunner, SystemCommandRunner};
use crate::dev_cleaner::schema::{DevCandidate, DevCleanerConfig};
use crate::elevation::is_elevated;
use crate::reconcile::triggers::WinDiskSpaceProvider;
use crate::service::protocol::parse_user_sid;
use crate::service::security::{
    create_dir_with_sddl, current_user_sid_string, verify_admin_only, wide, OwnedHandle,
};
use crate::storage::append_cleanup_log;

use super::cli::fixed_drives;
use super::delegate::{RunLock, ELEVATED_LOCK};
use super::evaluate::{file_in_use, DiskView, EvalDeps};
use super::history::append_run;
use super::profile::{
    check_user_protection_file, CleanProfile, Conditions, NotifyPolicy, ProfileRule, Schedule,
    ScheduledConfig,
};
use super::recycle::ShellRecycleBin;
use super::rules::{RunMode, ScheduledCatalog};
use super::runner::{
    log_entry, run_profile, CleanupExecutor, ItemOutcome, PipelineExecutor, RunDeps, RunOutcome,
    RunSummary,
};
use super::stop::{RuntimeProbe, WinProbe};
use super::tasks::{elevated_task, elevated_task_name, TaskBackend};
use super::tasks_com::ComTaskBackend;
use super::toast;

const DATA_DIR_NAME: &str = "ScanCleaner Scheduled";
/// SYSTEM and Administrators full control; Users may only read the results.
const DATA_DIR_SDDL: &str = "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
const UAC_TIMEOUT_MS: u32 = 120_000;
const MAX_DEPTH: usize = 64;

pub const EXIT_OK: i32 = 0;
pub const EXIT_REJECTED: i32 = 20;
pub const EXIT_FAILED: i32 = 21;

/// Known folders, never environment variables: the user controls those.
fn known_folder(id: &GUID) -> Result<PathBuf, String> {
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|e| e.message())?;
        let text = raw.to_string().map_err(|e| e.to_string());
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        text.map(PathBuf::from)
    }
}

pub fn elevated_data_dir() -> Result<PathBuf, String> {
    Ok(known_folder(&FOLDERID_ProgramData)?.join(DATA_DIR_NAME))
}

/// An executable a standard user can replace must never run elevated: replacing it would hand
/// over administrator rights.
pub fn check_location(
    exe: &Path,
    protected_roots: &[PathBuf],
    verify: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let why = "No disponible: la app no está instalada en una carpeta protegida (Archivos de \
               programa). Un ejecutable que otro proceso pueda reemplazar no debe correr con \
               privilegios de administrador.";
    let root = protected_roots
        .iter()
        .find(|r| exe.starts_with(r) && exe != r.as_path())
        .ok_or(why)?;
    let mut cursor = Some(exe);
    while let Some(p) = cursor {
        verify(p).map_err(|e| format!("{why} ({e})"))?;
        if p == root {
            break;
        }
        cursor = p.parent();
    }
    // Libraries are loaded from the same folder.
    let dir = exe.parent().ok_or(why)?;
    for entry in std::fs::read_dir(dir)
        .map_err(|e| format!("{why} ({e})"))?
        .flatten()
    {
        verify(&entry.path()).map_err(|e| format!("{why} ({e})"))?;
    }
    Ok(())
}

pub fn eligibility() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let roots: Vec<PathBuf> = [FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86]
        .iter()
        .filter_map(|id| known_folder(id).ok())
        .collect();
    check_location(&exe, &roots, &verify_admin_only)
}

/// What the elevated run needs. It travels inside the task, whose access list only
/// administrators can change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElevatedPlan {
    pub nombre: String,
    pub reglas: Vec<ProfileRule>,
    pub condiciones: Conditions,
    pub unidades: Vec<String>,
}

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Argumento no válido.".to_string());
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn admin_rules(profile: &CleanProfile, catalog: &ScheduledCatalog) -> Vec<ProfileRule> {
    profile
        .reglas
        .iter()
        .filter(|r| catalog.automatic_gate(r, RunMode::Elevated).is_ok())
        .cloned()
        .collect()
}

pub fn task_arguments(
    profile: &CleanProfile,
    catalog: &ScheduledCatalog,
) -> Result<String, String> {
    let plan = ElevatedPlan {
        nombre: profile.nombre.clone(),
        reglas: admin_rules(profile, catalog),
        // The elevated task is never tried again by itself: changing the retries of the profile
        // must not force the user to create it again.
        condiciones: Conditions {
            reintento_min: Conditions::default().reintento_min,
            reintentos_max: Conditions::default().reintentos_max,
            ..profile.condiciones.clone()
        },
        unidades: profile.unidades.clone(),
    };
    if plan.reglas.is_empty() {
        return Err("El perfil no incluye ninguna regla de administrador.".to_string());
    }
    let json = serde_json::to_vec(&plan).map_err(|e| e.to_string())?;
    Ok(format!(
        "--scheduled-clean --profile {} --elevated --plan {}",
        profile.id,
        to_hex(&json)
    ))
}

fn profile_from_plan(profile_id: &str, plan_hex: &str) -> Result<CleanProfile, String> {
    let plan: ElevatedPlan =
        serde_json::from_slice(&from_hex(plan_hex)?).map_err(|e| e.to_string())?;
    Ok(CleanProfile {
        id: profile_id.to_string(),
        nombre: plan.nombre,
        activo: true,
        pausado: false,
        tarea_elevada: true,
        programacion: Schedule::Inactividad,
        condiciones: plan.condiciones,
        reglas: plan.reglas,
        notificacion: NotifyPolicy::Siempre,
        unidades: plan.unidades,
    })
}

// ---------------------------------------------------------------------------------------------
// Requests from the app (one UAC prompt each) and their elevated side.
// ---------------------------------------------------------------------------------------------

/// Starts this executable elevated with `params` and returns its exit code.
pub fn run_elevated_verb(params: &str) -> Result<i32, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let verb_w = wide("runas");
    let file_w = wide(&exe.to_string_lossy());
    let params_w = wide(params);
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NO_CONSOLE | SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb_w.as_ptr()),
        lpFile: PCWSTR(file_w.as_ptr()),
        lpParameters: PCWSTR(params_w.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut sei) }
        .map_err(|e| format!("Elevación UAC cancelada o rechazada: {}", e.message()))?;
    let process = OwnedHandle(sei.hProcess);
    if unsafe { WaitForSingleObject(process.0, UAC_TIMEOUT_MS) } != WAIT_OBJECT_0 {
        return Err("La acción elevada sigue en curso; compruébalo en unos segundos.".to_string());
    }
    let mut code = 1u32;
    unsafe { GetExitCodeProcess(process.0, &mut code) }.map_err(|e| e.message())?;
    Ok(code as i32)
}

pub fn request_register(profile: &CleanProfile, catalog: &ScheduledCatalog) -> Result<(), String> {
    eligibility()?;
    task_arguments(profile, catalog)?;
    let sid = parse_user_sid(&current_user_sid_string()?)?;
    let json = serde_json::to_vec(profile).map_err(|e| e.to_string())?;
    let code = run_elevated_verb(&format!(
        "--register-elevated-task --user-sid {sid} --spec {}",
        to_hex(&json)
    ))?;
    match code {
        EXIT_OK => Ok(()),
        EXIT_REJECTED => Err(
            "La tarea elevada se rechazó: debe crearla la misma cuenta, con un perfil válido y la \
             app instalada en una carpeta protegida."
                .to_string(),
        ),
        _ => Err("No se pudo crear la tarea elevada.".to_string()),
    }
}

pub fn request_delete(profile_id: &str) -> Result<(), String> {
    match run_elevated_verb(&format!("--delete-elevated-task --profile {profile_id}"))? {
        EXIT_OK => Ok(()),
        _ => Err("No se pudo eliminar la tarea elevada.".to_string()),
    }
}

/// Elevated side of [`request_register`]: trusts nothing it receives.
pub fn register_elevated(user_sid: &str, spec_hex: &str) -> i32 {
    let checked = || -> Result<_, String> {
        if !is_elevated() {
            return Err("Sin privilegios.".to_string());
        }
        eligibility()?;
        // With another administrator's credentials the task would run as someone else.
        if current_user_sid_string()? != user_sid {
            return Err("Otra cuenta.".to_string());
        }
        let profile: CleanProfile =
            serde_json::from_slice(&from_hex(spec_hex)?).map_err(|e| e.to_string())?;
        let catalog = ScheduledCatalog::load()?;
        profile.validate(&catalog)?;
        let arguments = task_arguments(&profile, &catalog)?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(elevated_task(&profile, &exe, user_sid, arguments))
    };
    match checked() {
        Err(_) => EXIT_REJECTED,
        Ok(spec) => match ComTaskBackend.register(&spec) {
            Ok(()) => EXIT_OK,
            Err(_) => EXIT_FAILED,
        },
    }
}

pub fn delete_elevated(profile_id: &str) -> i32 {
    match ComTaskBackend.delete(&elevated_task_name(profile_id)) {
        Ok(()) => EXIT_OK,
        Err(_) => EXIT_FAILED,
    }
}

// ---------------------------------------------------------------------------------------------
// Deletion by verified handle.
// ---------------------------------------------------------------------------------------------

fn extended(path: &Path) -> Vec<u16> {
    OsString::from(format!(r"\\?\{}", path.display()))
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn open_no_follow(path: &Path) -> Result<OwnedHandle, String> {
    let w = extended(path);
    unsafe {
        CreateFileW(
            PCWSTR(w.as_ptr()),
            DELETE.0 | FILE_READ_ATTRIBUTES.0 | FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
    }
    .map(OwnedHandle)
    .map_err(|e| e.message())
}

fn final_path(h: &OwnedHandle) -> Result<PathBuf, String> {
    let mut buf = vec![0u16; 32 * 1024];
    let n = unsafe { GetFinalPathNameByHandleW(h.0, &mut buf, FILE_NAME_NORMALIZED) } as usize;
    if n == 0 || n >= buf.len() {
        return Err("No se pudo resolver la ruta real.".to_string());
    }
    let full = OsString::from_wide(&buf[..n]);
    let text = full.to_string_lossy();
    Ok(PathBuf::from(
        text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    ))
}

/// Deletes `path` only through handles whose real location is exactly the expected one, so a
/// folder swapped for a link meanwhile cannot redirect the deletion. Returns the freed bytes.
pub fn delete_verified(path: &Path) -> Result<u64, String> {
    delete_at(path, 0)
}

fn delete_at(path: &Path, depth: usize) -> Result<u64, String> {
    if depth > MAX_DEPTH {
        return Err("Carpeta demasiado profunda.".to_string());
    }
    let handle = open_no_follow(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(handle.0, &mut info) }.map_err(|e| e.message())?;
    if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(format!("Enlace omitido: {}", path.display()));
    }
    let real = final_path(&handle)?;
    if !real
        .to_string_lossy()
        .eq_ignore_ascii_case(&path.to_string_lossy())
    {
        return Err(format!("La ruta cambió de sitio: {}", path.display()));
    }
    let mut freed = 0;
    if info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
        for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            freed += delete_at(&path.join(entry.file_name()), depth + 1)?;
        }
    } else {
        freed = (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow);
    }
    let disposition = FILE_DISPOSITION_INFO {
        DeleteFile: true.into(),
    };
    unsafe {
        SetFileInformationByHandle(
            handle.0,
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .map_err(|e| e.message())?;
    Ok(freed)
}

struct HandleExecutor<'a> {
    pipeline: PipelineExecutor<'a>,
}

impl CleanupExecutor for HandleExecutor<'_> {
    fn run(&self, candidate: &DevCandidate, run_id: &str) -> ItemOutcome {
        if candidate.command.is_some() {
            return self.pipeline.run(candidate, run_id);
        }
        let path = Path::new(&candidate.path);
        let spec = &self.pipeline.catalog.catalog.blacklist_never;
        let out = match validate_dev_target_path(path, spec) {
            Err(v) => ItemOutcome {
                status: "blocked".to_string(),
                freed: 0,
                detail: Some(v.reason),
            },
            Ok(()) => match delete_verified(path) {
                Ok(freed) => ItemOutcome {
                    status: "deleted_permanent".to_string(),
                    freed,
                    detail: None,
                },
                Err(e) => ItemOutcome {
                    status: "failed".to_string(),
                    freed: 0,
                    detail: Some(e),
                },
            },
        };
        let _ = append_cleanup_log(&self.pipeline.log_dir, &log_entry(run_id, candidate, &out));
        out
    }

    fn drain_trash(&self, _path: &Path) -> Result<(), String> {
        Err("No disponible en la tarea elevada.".to_string())
    }
}

/// Entry point of `--scheduled-clean … --elevated`.
pub fn run_elevated(profile_id: &str, plan_hex: &str) -> RunOutcome {
    if !is_elevated() || eligibility().is_err() {
        return RunOutcome::Error;
    }
    let Ok(windows_dir) = known_folder(&FOLDERID_Windows) else {
        return RunOutcome::Error;
    };
    let Ok(program_data) = known_folder(&FOLDERID_ProgramData) else {
        return RunOutcome::Error;
    };
    // The task inherits the user's environment: child processes and rules get a clean one.
    let drive: String = windows_dir.to_string_lossy().chars().take(2).collect();
    std::env::set_var("SystemRoot", &windows_dir);
    std::env::set_var("windir", &windows_dir);
    std::env::set_var("SystemDrive", &drive);
    std::env::set_var("ProgramData", &program_data);
    std::env::set_var("PATH", windows_dir.join("System32"));
    std::env::set_var("PATHEXT", ".EXE");

    let Ok(profile) = profile_from_plan(profile_id, plan_hex) else {
        return RunOutcome::Error;
    };
    // The user's files can only stop this run, never widen it.
    let allowed = ScheduledConfig::load().is_ok_and(|c| {
        c.enabled
            && c.profile(profile_id)
                .is_some_and(|p| p.activo && !p.pausado && p.tarea_elevada)
    });
    if !allowed {
        return RunOutcome::Omitida;
    }
    let Some(_lock) = RunLock::acquire(ELEVATED_LOCK) else {
        return RunOutcome::Omitida;
    };
    let dir = program_data.join(DATA_DIR_NAME);
    if create_dir_with_sddl(&dir, DATA_DIR_SDDL).is_err() || verify_admin_only(&dir).is_err() {
        return RunOutcome::Error;
    }

    let run_id = uuid::Uuid::new_v4().to_string();
    let summary = match run_with(&profile, &dir, &run_id, &windows_dir, &program_data, &drive) {
        Ok(s) => s,
        Err(e) => {
            RunSummary::new(&profile, RunMode::Elevated, &run_id).finish(RunOutcome::Error, Some(e))
        }
    };
    let _ = append_run(&dir, &summary);
    // TODO: verificar que Windows muestra toasts emitidos desde un proceso elevado.
    toast::notify_run(&profile.notificacion, &summary);
    summary.outcome
}

fn run_with(
    profile: &CleanProfile,
    dir: &Path,
    run_id: &str,
    windows_dir: &Path,
    program_data: &Path,
    drive: &str,
) -> Result<RunSummary, String> {
    check_user_protection_file(&crate::protection::user_protection_config_path())?;
    let catalog = ScheduledCatalog::load()?;
    let runner = SystemCommandRunner;
    let expand = |template: &str| -> Option<PathBuf> {
        let rest = |var: &str, base: &Path| {
            template
                .strip_prefix(var)
                .map(|r| base.join(r.trim_start_matches('\\')))
        };
        rest("%SystemRoot%", windows_dir)
            .or_else(|| rest("%ProgramData%", program_data))
            .or_else(|| (template == "%SystemDrive%").then(|| PathBuf::from(drive)))
    };
    let probe = WinProbe::default();
    let executor = HandleExecutor {
        pipeline: PipelineExecutor {
            catalog: &catalog,
            runner: &runner as &dyn CommandRunner,
            log_dir: dir.to_path_buf(),
        },
    };
    let deps = RunDeps {
        eval: EvalDeps {
            catalog: &catalog,
            view: &DiskView,
            dev_config: DevCleanerConfig::default(),
            report: &|_| Err("No se usa en la tarea elevada.".to_string()),
            runner: &runner,
            recycle: &ShellRecycleBin,
            expand: &expand,
            drives: fixed_drives(),
            // Every gaming rule works without administrator.
            steam_root: None,
            now_ts: chrono::Utc::now().timestamp(),
        },
        executor: &executor,
        space: &WinDiskSpaceProvider,
        probe: &probe as &dyn RuntimeProbe,
        in_use: &file_in_use,
        log_dir: dir.to_path_buf(),
        attended: false,
        on_progress: &|_, _| {},
    };
    Ok(run_profile(profile, RunMode::Elevated, &deps, run_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_executables_a_standard_user_can_replace() {
        let pf = tempfile::tempdir().unwrap();
        let app = pf.path().join("App");
        std::fs::create_dir(&app).unwrap();
        let exe = app.join("scancleaner.exe");
        std::fs::write(&exe, b"x").unwrap();
        std::fs::write(app.join("lib.dll"), b"x").unwrap();
        let roots = [pf.path().to_path_buf()];
        let ok = |_: &Path| Ok(());

        assert!(check_location(&exe, &roots, &ok).is_ok());
        // Portable copy outside the protected folders, whatever its permissions.
        assert!(check_location(Path::new("D:\\portable\\s.exe"), &roots, &ok).is_err());
        // Any writable link of the chain: the exe, its folder, or a library next to it.
        for weak in [exe.clone(), app.clone(), app.join("lib.dll")] {
            let verify = |p: &Path| {
                if p == weak {
                    Err("escribible".to_string())
                } else {
                    Ok(())
                }
            };
            assert!(check_location(&exe, &roots, &verify).is_err(), "{weak:?}");
        }
        // Real permissions: a user folder is writable.
        assert!(check_location(&exe, &roots, &verify_admin_only).is_err());
        // The test binary itself runs from a user folder.
        assert!(eligibility().is_err());
    }

    #[test]
    fn the_task_carries_only_admin_rules() {
        let catalog = ScheduledCatalog::load().unwrap();
        let mut p = CleanProfile::default_weekly();
        assert!(task_arguments(&p, &catalog).is_err());
        p.reglas.push(ProfileRule::new("sys-win-temp", Some(48)));
        // Review level, not promoted.
        p.reglas.push(ProfileRule::new("sys-dism-cleanup", None));
        let args = task_arguments(&p, &catalog).unwrap();
        let hex = args.rsplit(' ').next().unwrap();
        let back = profile_from_plan(&p.id, hex).unwrap();
        let ids: Vec<&str> = back.reglas.iter().map(|r| r.rule_id.as_str()).collect();
        assert_eq!(ids, ["sys-win-temp"]);
        // Retries are not part of the elevated task: changing them must not ask for UAC again.
        p.condiciones.reintento_min = 60;
        p.condiciones.reintentos_max = 0;
        assert_eq!(task_arguments(&p, &catalog).unwrap(), args);
        assert!(profile_from_plan("x", "zz").is_err());
        assert!(profile_from_plan("x", "7b7d").is_err());
    }

    #[test]
    fn verified_delete_refuses_a_path_that_goes_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let base = PathBuf::from(base.to_string_lossy().trim_start_matches(r"\\?\"));
        let real = base.join("real");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("victim.txt"), b"keep").unwrap();
        let link = base.join("link");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&real)
            .output()
            .is_ok_and(|o| o.status.success());
        assert!(made, "no se pudo crear la unión de prueba");
        assert!(delete_verified(&link.join("victim.txt")).is_err());
        assert!(delete_verified(&link).is_err());
        assert!(real.join("victim.txt").exists());
    }
}
