//! Gaming rules on top of the existing cleanup pipeline: same catalog format, same plans, same
//! validation. The only additions are the rules themselves and "a game is running".

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::activity::GAME_RUNNING;
use super::catalog::{check_sources, tried_on_family};
use super::steam;
use crate::dev_cleaner::blacklist::validate_dev_target_path;
use crate::dev_cleaner::executor::build_dev_cleanup_plan;
use crate::dev_cleaner::process::{matching_blocking_processes, CommandRunner};
use crate::dev_cleaner::resolver::{measure_dir_no_reparse, resolve_non_project_rules};
use crate::dev_cleaner::schema::{
    DevCandidate, DevCleanupPlan, DevPreviewItemInput, DevPreviewRequest, DevRule, DevRulesCatalog,
    DockerWslInfo, SafetyLevel, Source, Verification,
};

const STEAM_SHADER_CACHE: &str = "steam_shader_cache";

/// Every gaming rule, also the ones waiting for verification.
pub fn all_rules() -> Result<Vec<DevRule>, String> {
    let rules = DevRulesCatalog::load_embedded()?.gaming_rules;
    for rule in &rules {
        check_rule(rule)?;
    }
    Ok(rules)
}

fn check_rule(rule: &DevRule) -> Result<(), String> {
    let sources: Vec<&Source> = rule.fuentes.iter().collect();
    check_sources(
        "regla",
        &rule.id,
        rule.enabled,
        rule.todo.as_deref(),
        &sources,
    )?;
    if rule.verificado.is_none() {
        return Err(format!("rule {}: no verification date.", rule.id));
    }
    if !rule
        .precondiciones
        .blocking_processes
        .iter()
        .any(|p| p == GAME_RUNNING)
    {
        return Err(format!("rule {}: missing «{GAME_RUNNING}».", rule.id));
    }
    Ok(())
}

/// Verified rules, whatever the Windows version.
pub fn enabled_rules() -> Result<Vec<DevRule>, String> {
    Ok(all_rules()?.into_iter().filter(|r| r.enabled).collect())
}

/// The existing catalog with only the gaming rules that may run on this Windows.
pub fn active_catalog(windows_build: Option<u32>) -> Result<DevRulesCatalog, String> {
    let mut catalog = DevRulesCatalog::load_embedded()?;
    catalog.rules = enabled_rules()?
        .into_iter()
        .filter(|r| {
            r.verificado
                .as_ref()
                .zip(windows_build)
                .is_some_and(|(v, b)| tried_on_family(v, b))
        })
        .collect();
    catalog.validate()?;
    Ok(catalog)
}

/// A rule that is not offered, and why.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingRule {
    pub id: String,
    pub nombre: String,
    pub motivo: String,
    pub fuentes: Vec<Source>,
    pub verificado: Option<Verification>,
}

pub fn pending_rules(active: &DevRulesCatalog) -> Result<Vec<PendingRule>, String> {
    Ok(all_rules()?
        .into_iter()
        .filter(|r| !active.rules.iter().any(|a| a.id == r.id))
        .map(|r| PendingRule {
            motivo: match r.todo {
                Some(_) => format!("[[rules.{}.todo]]", r.id),
                None => "[[gaming.cleaning.notVerified]]".into(),
            },
            id: r.id,
            nombre: r.nombre,
            fuentes: r.fuentes,
            verificado: r.verificado,
        })
        .collect())
}

pub fn candidates(
    catalog: &DevRulesCatalog,
    runner: &dyn CommandRunner,
    steam_root: Option<&Path>,
) -> Vec<DevCandidate> {
    let running = runner.running_processes();
    let mut out = resolve_non_project_rules(
        &catalog.rules,
        &catalog.blacklist_never,
        &HashSet::new(),
        &running,
        runner,
        &no_docker(),
        &mut Vec::new(),
    );
    for rule in &catalog.rules {
        if rule.ubicacion.special_detector.as_deref() == Some(STEAM_SHADER_CACHE)
            && rule.nivel != SafetyLevel::Nunca
        {
            if let Some(root) = steam_root {
                out.extend(steam_shader_caches(rule, catalog, root, &running));
            }
        }
    }
    for c in &mut out {
        c.preselected = false;
    }
    out
}

/// `steamapps\shadercache\<appid>`, named after the manifest of the game.
fn steam_shader_caches(
    rule: &DevRule,
    catalog: &DevRulesCatalog,
    steam_root: &Path,
    running: &HashSet<String>,
) -> Vec<DevCandidate> {
    let names: HashMap<u32, String> = steam::installed_games(steam_root, i64::MAX, u32::MAX)
        .into_iter()
        .map(|g| (g.app_id, g.nombre))
        .collect();
    let mut out = Vec::new();
    for library in steam::library_paths(steam_root) {
        let Ok(entries) = fs::read_dir(library.join("steamapps").join("shadercache")) else {
            continue;
        };
        for entry in entries.flatten() {
            let path: PathBuf = entry.path();
            let Some(app_id) = entry
                .file_name()
                .to_str()
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            if !path.is_dir() || validate_dev_target_path(&path, &catalog.blacklist_never).is_err()
            {
                continue;
            }
            let (size_bytes, item_count, last_modified_ts) = measure_dir_no_reparse(&path);
            if item_count == 0 {
                continue;
            }
            let label = names
                .get(&app_id)
                .cloned()
                .unwrap_or_else(|| crate::msg!("gaming.cleaning.uninstalledGame", appId = app_id));
            let blocking =
                matching_blocking_processes(&rule.precondiciones.blocking_processes, running);
            out.push(DevCandidate {
                id: format!("{}:{}", rule.id, path.to_string_lossy()),
                rule_id: rule.id.clone(),
                nombre: crate::msg!("gaming.cleaning.steamShaders", label = label),
                categoria: rule.categoria,
                tipo: rule.tipo,
                nivel: rule.nivel,
                path: path.to_string_lossy().into_owned(),
                extra_paths: Vec::new(),
                delete_dir_contents_only: false,
                project_name: None,
                project_root: None,
                project_age_days: None,
                no_git_repo: false,
                size_bytes,
                item_count,
                last_modified_ts,
                method: rule.metodo.tipo,
                command: None,
                pre_commands: Vec::new(),
                allow_recycle_bin_option: rule.metodo.allow_recycle_bin_option,
                requires_admin: rule.precondiciones.requires_admin,
                warning: (!blocking.is_empty()).then(|| {
                    crate::msg!(
                        "gaming.cleaning.skippedWhile",
                        processes = blocking.join(", ")
                    )
                }),
                blocking_processes_running: blocking,
                blocking_processes_spec: rule.precondiciones.blocking_processes.clone(),
                blocked_reason: None,
                como_regenerar: rule.como_regenerar.clone(),
                preselected: false,
            });
        }
    }
    out
}

/// Plan for the chosen ids. The candidates are looked up again here: the window never sends paths.
pub fn plan(
    ids: &HashSet<String>,
    catalog: &DevRulesCatalog,
    runner: &dyn CommandRunner,
    steam_root: Option<&Path>,
) -> DevCleanupPlan {
    let items = candidates(catalog, runner, steam_root)
        .into_iter()
        .filter(|c| ids.contains(&c.id))
        .map(|candidate| DevPreviewItemInput {
            candidate,
            use_recycle_bin: true,
        })
        .collect();
    build_dev_cleanup_plan(DevPreviewRequest { items }, catalog, runner)
}

fn no_docker() -> DockerWslInfo {
    DockerWslInfo {
        docker_available: false,
        daemon_running: false,
        vhdx_notice: String::new(),
        compact_instructions: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::activity::tests::{Fixed, NoProcesses};
    use super::super::activity::GameAwareRunner;
    use super::*;
    use crate::cleaner::guardrails::SandboxGuard;
    use crate::dev_cleaner::executor::execute_dev_cleanup_plan;
    use crate::dev_cleaner::schema::CleanMethodKind;
    use crate::scheduled::profile::CleanProfile;
    use crate::scheduled::rules::ScheduledCatalog;
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_RUNNING_D3D_FULL_SCREEN};

    const IDLE: Fixed = Fixed(Some(QUNS_ACCEPTS_NOTIFICATIONS));
    const GAME: Fixed = Fixed(Some(QUNS_RUNNING_D3D_FULL_SCREEN));

    fn runner(probe: &Fixed) -> GameAwareRunner<'_> {
        GameAwareRunner {
            inner: &NoProcesses,
            probe,
        }
    }

    /// The Steam rule as if it were verified, deleting inside a temporary folder only.
    fn steam_rule_enabled() -> DevRulesCatalog {
        let mut catalog = DevRulesCatalog::load_embedded().unwrap();
        let mut rule = catalog
            .gaming_rules
            .iter()
            .find(|r| r.ubicacion.special_detector.as_deref() == Some(STEAM_SHADER_CACHE))
            .unwrap()
            .clone();
        rule.enabled = true;
        rule.metodo.tipo = CleanMethodKind::BorradoPermanente;
        rule.metodo.allow_recycle_bin_option = false;
        catalog.rules = vec![rule];
        catalog
    }

    fn steam_fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("steamapps");
        for id in ["252950", "999", "no-es-un-juego"] {
            fs::create_dir_all(apps.join("shadercache").join(id)).unwrap();
            fs::write(apps.join("shadercache").join(id).join("x.bin"), b"12345").unwrap();
        }
        fs::write(
            apps.join("appmanifest_252950.acf"),
            "\"AppState\" { \"appid\" \"252950\" \"name\" \"Juego\" }",
        )
        .unwrap();
        fs::create_dir_all(apps.join("common").join("Juego")).unwrap();
        fs::write(apps.join("common").join("Juego").join("partida.sav"), b"1").unwrap();
        dir
    }

    #[test]
    fn every_embedded_rule_has_sources_date_and_the_game_precondition() {
        assert!(!all_rules().unwrap().is_empty());
    }

    #[test]
    fn a_rule_cannot_be_enabled_without_an_official_source() {
        for rule in all_rules().unwrap() {
            let mut r = rule;
            r.enabled = true;
            r.fuentes
                .retain(|s| s.solo_indice || s.url.contains("github.com"));
            assert!(check_rule(&r).is_err(), "{}", r.id);
        }
    }

    #[test]
    fn shader_rules_are_to_review_and_say_what_deleting_costs() {
        for r in all_rules()
            .unwrap()
            .iter()
            .filter(|r| r.id.contains("shader"))
        {
            assert_eq!(r.nivel, SafetyLevel::Revisar);
            let cost = crate::i18n::resolve_in("es", &r.como_regenerar);
            assert!(cost.contains("obliga a recompilar los shaders"));
        }
    }

    #[test]
    fn rules_waiting_for_verification_are_never_offered() {
        for build in [Some(19045), Some(26200), None] {
            let active = active_catalog(build).unwrap();
            assert!(active.rules.is_empty());
            assert_eq!(
                pending_rules(&active).unwrap().len(),
                all_rules().unwrap().len()
            );
        }
    }

    #[test]
    fn rules_are_outside_the_dev_catalog_and_only_verified_ones_can_be_scheduled() {
        let dev = DevRulesCatalog::load_embedded().unwrap();
        let scheduled = ScheduledCatalog::load_with(&crate::scheduled::rules::NoComputer).unwrap();
        let profile = CleanProfile::default_weekly();
        for r in all_rules().unwrap() {
            assert!(!dev.rules.iter().any(|d| d.id == r.id));
            assert_eq!(scheduled.get(&r.id).is_some(), r.enabled, "{}", r.id);
            assert!(!serde_json::to_string(&profile).unwrap().contains(&r.id));
        }
    }

    #[test]
    fn steam_shader_caches_are_named_and_never_preselected() {
        let dir = steam_fixture();
        let found = candidates(&steam_rule_enabled(), &runner(&IDLE), Some(dir.path()));
        let mut names: Vec<String> = found
            .iter()
            .map(|c| crate::i18n::resolve_in("es", &c.nombre))
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "Shaders de Steam: Juego",
                "Shaders de Steam: juego 999, ya no instalado"
            ]
        );
        assert!(found.iter().all(|c| !c.preselected && c.size_bytes == 5));
        assert!(found.iter().all(|c| c.path.contains("shadercache")));
    }

    #[test]
    fn a_plan_only_takes_what_the_scan_finds() {
        let dir = steam_fixture();
        let game = dir.path().join("steamapps").join("common").join("Juego");
        let ids: HashSet<String> = [
            game.to_string_lossy().into_owned(),
            format!("gaming-steam-shader-cache:{}", game.to_string_lossy()),
            "inventado".into(),
        ]
        .into();
        let p = plan(
            &ids,
            &steam_rule_enabled(),
            &runner(&IDLE),
            Some(dir.path()),
        );
        assert!(p.items.is_empty() && p.blocked_items.is_empty());
    }

    #[test]
    fn with_a_game_running_the_plan_warns_and_nothing_is_deleted() {
        let dir = steam_fixture();
        let catalog = steam_rule_enabled();
        let cache = dir.path().join("steamapps/shadercache/252950");
        let ids: HashSet<String> = candidates(&catalog, &runner(&IDLE), Some(dir.path()))
            .into_iter()
            .map(|c| c.id)
            .collect();
        let p = plan(&ids, &catalog, &runner(&GAME), Some(dir.path()));
        let warnings: Vec<String> = p
            .warnings
            .iter()
            .map(|w| crate::i18n::resolve_in("es", w))
            .collect();
        assert!(warnings.iter().all(|w| w.contains("juego en curso")) && !warnings.is_empty());

        let logs = tempfile::tempdir().unwrap();
        let guard = SandboxGuard::new(dir.path());
        let run = |probe: &Fixed| {
            execute_dev_cleanup_plan(
                &p,
                &catalog,
                &runner(probe),
                Some(logs.path()),
                Some(&guard),
            )
        };
        let blocked = run(&GAME);
        assert_eq!(blocked.skipped_count, p.items.len());
        assert!(cache.join("x.bin").exists());

        let done = run(&IDLE);
        assert_eq!(done.succeeded_count, p.items.len());
        assert!(!cache.exists());
        assert!(dir
            .path()
            .join("steamapps/common/Juego/partida.sav")
            .exists());
    }
}
