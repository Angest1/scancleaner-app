//! Manual module "Apps preinstaladas": lists the Appx/MSIX packages of the current user and
//! removes the chosen ones through `PackageManager`. Never part of the scheduled cleanup; it does
//! not touch provisioned packages, the system image, the registry, policies or services.

use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use windows::core::HSTRING;
use windows::ApplicationModel::PackageSignatureKind;
use windows::Management::Deployment::PackageManager;

use crate::scanner::model::ScanTree;

use super::measure_app_dir_fast;

/// Name prefixes of packages the system or other apps rely on.
const BLACKLIST: &[(&str, &str)] = &[
    ("microsoft.windowsstore", "Microsoft Store"),
    ("microsoft.storepurchaseapp", "Microsoft Store"),
    ("microsoft.services.store", "Microsoft Store"),
    (
        "microsoft.desktopappinstaller",
        "[[apps.component.appInstaller]]",
    ),
    ("microsoft.winget.", "[[apps.component.appInstaller]]"),
    // Holds the Linux distributions of the user.
    (
        "microsoftcorporationii.windowssubsystemforlinux",
        "[[apps.component.wsl]]",
    ),
    ("microsoft.windows.", "[[apps.component.windows]]"),
    ("microsoftwindows.", "[[apps.component.shell]]"),
    ("windows.", "[[apps.component.windows]]"),
    ("microsoft.sechealthui", "[[apps.component.security]]"),
    ("microsoft.aad.", "[[apps.component.signIn]]"),
    ("microsoft.accountscontrol", "[[apps.component.signIn]]"),
    ("microsoft.lockapp", "[[apps.component.lockScreen]]"),
    ("microsoft.creddialoghost", "[[apps.component.signIn]]"),
    ("microsoft.bioenrollment", "Windows Hello"),
    ("microsoft.ecapp", "[[apps.component.windows]]"),
    ("microsoft.asynctextservice", "[[apps.component.windows]]"),
    ("microsoft.win32webviewhost", "[[apps.component.windows]]"),
    ("microsoft.xboxgamecallableui", "[[apps.component.windows]]"),
    (
        "microsoft.languageexperiencepack",
        "[[apps.component.language]]",
    ),
    ("microsoft.microsoftedge", "Microsoft Edge"),
    ("microsoft.ui.xaml", "[[apps.component.library]]"),
    ("microsoft.vclibs", "[[apps.component.library]]"),
    ("microsoft.net.", "[[apps.component.library]]"),
    ("microsoft.windowsappruntime", "[[apps.component.library]]"),
    ("microsoft.winappruntime", "[[apps.component.library]]"),
];
/// Ordinary apps that share a prefix with the components above.
const NOT_COMPONENTS: &[&str] = &["microsoft.windows.photos", "microsoft.windows.devhome"];

#[derive(Debug, Clone, Default)]
pub struct PackageFacts {
    pub full_name: String,
    pub family_name: String,
    pub name: String,
    pub display_name: String,
    pub publisher: String,
    pub version: String,
    pub install_path: Option<String>,
    pub is_framework: bool,
    pub is_resource: bool,
    pub is_system: bool,
    /// Full names of the packages it needs.
    pub dependencies: Vec<String>,
}

/// `PackageManager`, restricted to the current user.
pub trait PackageSource: Send + Sync {
    fn list(&self) -> Result<Vec<PackageFacts>, String>;
    fn remove_for_current_user(&self, full_name: &str) -> Result<(), String>;
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreinstalledApp {
    pub full_name: String,
    pub family_name: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size_bytes: Option<u64>,
    pub is_system: bool,
    pub install_location: Option<String>,
    /// Why it cannot be removed; `None` if it can.
    pub locked_reason: Option<String>,
}

pub fn lock_reason(p: &PackageFacts, needed: &HashSet<String>) -> Option<String> {
    if p.is_system {
        return Some("[[apps.lock.system]]".to_string());
    }
    if p.is_framework || p.is_resource {
        return Some("[[apps.lock.library]]".to_string());
    }
    if needed.contains(&p.full_name) {
        return Some("[[apps.lock.needed]]".to_string());
    }
    let name = p.name.to_ascii_lowercase();
    // Without a readable identity there is nothing to check against.
    if name.is_empty() || p.full_name.is_empty() {
        return Some("[[apps.lock.unidentified]]".to_string());
    }
    if NOT_COMPONENTS.contains(&name.as_str()) {
        return None;
    }
    BLACKLIST
        .iter()
        .find(|(prefix, _)| name.starts_with(prefix))
        .map(|(_, what)| crate::msg!("apps.lock.protected", what = what))
}

fn needed_by_others(packages: &[PackageFacts]) -> HashSet<String> {
    packages
        .iter()
        .flat_map(|p| p.dependencies.iter().cloned())
        .collect()
}

pub fn list_apps(
    source: &dyn PackageSource,
    trees: &[&ScanTree],
) -> Result<Vec<PreinstalledApp>, String> {
    let packages = source.list()?;
    let needed = needed_by_others(&packages);
    let mut apps: Vec<PreinstalledApp> = packages
        .into_par_iter()
        .map(|p| PreinstalledApp {
            locked_reason: lock_reason(&p, &needed),
            size_bytes: p
                .install_path
                .as_deref()
                .and_then(|path| measure_app_dir_fast(path, trees, true)),
            name: if p.display_name.is_empty() {
                p.name
            } else {
                p.display_name
            },
            full_name: p.full_name,
            family_name: p.family_name,
            publisher: p.publisher,
            version: p.version,
            is_system: p.is_system,
            install_location: p.install_path,
        })
        .collect();
    apps.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    Ok(apps)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovalOutcome {
    pub full_name: String,
    pub family_name: String,
    pub name: String,
    pub install_location: Option<PathBuf>,
    pub error: Option<String>,
}

/// Checks every package again: the list on screen may be stale or forged.
pub fn remove_apps(
    source: &dyn PackageSource,
    full_names: &[String],
) -> Result<Vec<RemovalOutcome>, String> {
    let packages = source.list()?;
    let needed = needed_by_others(&packages);
    Ok(full_names
        .iter()
        .map(|wanted| {
            let Some(p) = packages.iter().find(|p| &p.full_name == wanted) else {
                return RemovalOutcome {
                    full_name: wanted.clone(),
                    family_name: String::new(),
                    name: wanted.clone(),
                    install_location: None,
                    error: Some("[[errors.apps.notInstalled]]".to_string()),
                };
            };
            let error = match lock_reason(p, &needed) {
                Some(reason) => Some(reason),
                None => source.remove_for_current_user(wanted).err(),
            };
            RemovalOutcome {
                full_name: p.full_name.clone(),
                family_name: p.family_name.clone(),
                name: if p.display_name.is_empty() {
                    p.name.clone()
                } else {
                    p.display_name.clone()
                },
                install_location: p.install_path.clone().map(PathBuf::from),
                error,
            }
        })
        .collect())
}

pub struct WinPackageSource;

impl PackageSource for WinPackageSource {
    // TODO: verificar; WinRT no expone la marca «no removible» de `Get-AppxPackage`. Los paquetes
    // que la tengan y no sean de sistema los rechaza `PackageManager` al desinstalar.
    fn list(&self) -> Result<Vec<PackageFacts>, String> {
        let pm = PackageManager::new().map_err(|e| e.message())?;
        // The empty SID means the current user.
        let found = pm
            .FindPackagesByUserSecurityId(&HSTRING::new())
            .map_err(|e| e.message())?;
        let text = |h: windows::core::Result<HSTRING>| h.map(|h| h.to_string()).unwrap_or_default();
        Ok(found
            .into_iter()
            .filter_map(|pkg| {
                let id = pkg.Id().ok()?;
                Some(PackageFacts {
                    full_name: text(id.FullName()),
                    family_name: text(id.FamilyName()),
                    name: text(id.Name()),
                    display_name: text(pkg.DisplayName()),
                    publisher: text(pkg.PublisherDisplayName()),
                    version: id
                        .Version()
                        .map(|v| format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision))
                        .unwrap_or_default(),
                    install_path: pkg
                        .InstalledPath()
                        .ok()
                        .map(|h| h.to_string())
                        .filter(|s| !s.is_empty()),
                    is_framework: pkg.IsFramework().unwrap_or(true),
                    is_resource: pkg.IsResourcePackage().unwrap_or(true),
                    // Unknown origin counts as system.
                    is_system: pkg
                        .SignatureKind()
                        .map_or(true, |k| k == PackageSignatureKind::System),
                    dependencies: pkg
                        .Dependencies()
                        .map(|deps| {
                            deps.into_iter()
                                .filter_map(|d| Some(text(d.Id().ok()?.FullName())))
                                .collect()
                        })
                        .unwrap_or_default(),
                })
            })
            .collect())
    }

    fn remove_for_current_user(&self, full_name: &str) -> Result<(), String> {
        let pm = PackageManager::new().map_err(|e| e.message())?;
        // This overload removes the package for the calling user only.
        let result = pm
            .RemovePackageAsync(&HSTRING::from(full_name))
            .and_then(|op| op.get())
            .map_err(|e| e.message())?;
        match result.ExtendedErrorCode() {
            Ok(code) if code.is_err() => {
                let text = result.ErrorText().unwrap_or_default().to_string();
                Err(if text.is_empty() {
                    code.message()
                } else {
                    text
                })
            }
            _ => Ok(()),
        }
    }
}

/// Store page of a package, to install it again.
pub fn store_uri(family_name: &str) -> Result<String, String> {
    let valid = (3..=128).contains(&family_name.len())
        && family_name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if !valid {
        return Err("[[errors.apps.invalidPackage]]".to_string());
    }
    Ok(format!("ms-windows-store://pdp/?PFN={family_name}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        packages: Vec<PackageFacts>,
        removed: Mutex<Vec<String>>,
    }

    impl PackageSource for Fake {
        fn list(&self) -> Result<Vec<PackageFacts>, String> {
            Ok(self.packages.clone())
        }
        fn remove_for_current_user(&self, full_name: &str) -> Result<(), String> {
            self.removed.lock().unwrap().push(full_name.to_string());
            Ok(())
        }
    }

    fn pkg(name: &str) -> PackageFacts {
        PackageFacts {
            full_name: format!("{name}_1_x64__pub"),
            family_name: format!("{name}_pub"),
            name: name.to_string(),
            ..PackageFacts::default()
        }
    }

    fn source() -> Fake {
        let mut system = pkg("Contoso.System");
        system.is_system = true;
        let mut framework = pkg("Contoso.Framework");
        framework.is_framework = true;
        let dep = pkg("Contoso.Dependency");
        let mut app = pkg("Contoso.App");
        app.dependencies = vec![dep.full_name.clone()];
        Fake {
            packages: vec![
                system,
                framework,
                dep,
                app,
                pkg("Microsoft.WindowsStore"),
                pkg("Microsoft.DesktopAppInstaller"),
                pkg("MicrosoftWindows.Client.CBS"),
                pkg("Microsoft.Windows.StartMenuExperienceHost"),
                pkg("Microsoft.Windows.Photos"),
                pkg("Microsoft.BingWeather"),
            ],
            removed: Mutex::default(),
        }
    }

    #[test]
    fn system_frameworks_dependencies_and_blacklist_are_locked() {
        let apps = list_apps(&source(), &[]).unwrap();
        let mut free: Vec<&str> = apps
            .iter()
            .filter(|a| a.locked_reason.is_none())
            .map(|a| a.name.as_str())
            .collect();
        free.sort_unstable();
        assert_eq!(
            free,
            [
                "Contoso.App",
                "Microsoft.BingWeather",
                "Microsoft.Windows.Photos"
            ]
        );
    }

    #[test]
    fn locked_packages_are_refused_again_when_removing() {
        let src = source();
        let all: Vec<String> = src.packages.iter().map(|p| p.full_name.clone()).collect();
        let out = remove_apps(&src, &all).unwrap();
        assert_eq!(
            *src.removed.lock().unwrap(),
            [
                "Contoso.App_1_x64__pub",
                "Microsoft.Windows.Photos_1_x64__pub",
                "Microsoft.BingWeather_1_x64__pub"
            ]
        );
        assert_eq!(out.iter().filter(|o| o.error.is_some()).count(), 7);
        let gone = remove_apps(&src, &["nada".to_string()]).unwrap();
        assert!(gone[0].error.is_some());
    }

    #[test]
    fn store_link_accepts_only_a_family_name() {
        assert!(store_uri("Microsoft.BingWeather_8wekyb3d8bbwe").is_ok());
        assert!(store_uri("x&y=\" calc").is_err());
    }
}
