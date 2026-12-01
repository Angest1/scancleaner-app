//! Community catalog of cleaners per app. A cleaner is a declarative JSON file in `cleaners/apps/`,
//! embedded at build time. It becomes an ordinary `DevRule` (folder contents, Recycle Bin, blocking
//! processes), so detection, plans, blocks and deletion are the ones of the Dev cleaner; this
//! module only adds the format, its validation and the "is the app installed" check.
//! Browsers are not here (phase P2-03 reuses `Template` and `CleanerFile`).

pub mod paths;
pub mod winapp2;

use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::dev_cleaner::process::{matching_blocking_processes, CommandRunner};
use crate::dev_cleaner::resolver::resolve_non_project_rules;
use crate::dev_cleaner::schema::{
    BlacklistNeverSpec, CleanMethodKind, DevCandidate, DevRule, DevRulesCatalog, DockerWslInfo,
    RuleCategory, RuleDetection, RuleKind, RuleLocation, RuleMethod, RulePreconditions,
    SafetyLevel,
};
use paths::{resolve_checked, Env, Template};

/// Cleaner ids a maintainer has promoted to `seguro`. Closed list, empty today; the same list is
/// in `scripts/validate-cleaners.mjs`.
pub const PROMOTABLE: [&str; 0] = [];

/// Every file of `cleaners/apps/`; a test checks the folder has no file outside this list.
const EMBEDDED: [(&str, &str); 5] = [
    (
        "discord",
        include_str!("../../../cleaners/apps/discord.json"),
    ),
    ("slack", include_str!("../../../cleaners/apps/slack.json")),
    (
        "spotify",
        include_str!("../../../cleaners/apps/spotify.json"),
    ),
    ("teams", include_str!("../../../cleaners/apps/teams.json")),
    ("zoom", include_str!("../../../cleaners/apps/zoom.json")),
];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CleanerFile {
    pub schema_version: u32,
    pub id: String,
    pub nombre: String,
    pub mantenedores: Vec<String>,
    pub deteccion: Detection,
    pub carpetas_app: Vec<String>,
    pub limpiadores: Vec<Cleaner>,
}

/// Any of these says the app is installed. Read only.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Detection {
    #[serde(default)]
    pub carpetas: Vec<String>,
    #[serde(default)]
    pub ejecutables: Vec<String>,
    /// Name shown in Windows' installed programs list (start of the name).
    #[serde(default)]
    pub desinstalar: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cleaner {
    pub id: String,
    /// `[[community.<id>.name]]`
    pub nombre: String,
    pub rutas: Vec<String>,
    pub nivel: SafetyLevel,
    /// Only a maintainer promotes a cleaner to `seguro`.
    #[serde(default)]
    pub promovido_por: Option<String>,
    #[serde(default)]
    pub procesos: Vec<String>,
    /// `[[community.<id>.loses]]`
    pub que_se_pierde: String,
    pub evidencia: Evidence,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub todo: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    /// `[[community.<id>.evidence]]`
    pub texto: String,
    #[serde(default)]
    pub url: Option<String>,
    pub fecha: String,
    /// `19045.6466` style: where the paths were seen. Empty: nothing tried on a real system.
    #[serde(default)]
    pub builds: Vec<String>,
}

fn yes() -> bool {
    true
}

fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_process(s: &str) -> bool {
    s.len() <= 64
        && s.to_ascii_lowercase().ends_with(".exe")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

fn is_github_user(s: &str) -> bool {
    (1..=39).contains(&s.len())
        && !s.starts_with('-')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

fn key(cleaner: &str, name: &str) -> String {
    format!("[[community.{cleaner}.{name}]]")
}

impl CleanerFile {
    /// Every rule of the format. `spec` is the never-list of the Dev cleaner.
    pub fn validate(&self, spec: &BlacklistNeverSpec) -> Result<(), String> {
        self.validate_with(spec, &PROMOTABLE)
    }

    /// `promotable`: ids of cleaners a maintainer has promoted to `seguro`.
    pub fn validate_with(
        &self,
        spec: &BlacklistNeverSpec,
        promotable: &[&str],
    ) -> Result<(), String> {
        let err = |m: &str| Err(format!("{}: {m}", self.id));
        if self.schema_version != 1 || !is_slug(&self.id) || self.nombre.trim().is_empty() {
            return err("schemaVersion must be 1, id a slug and nombre not empty.");
        }
        if self.mantenedores.is_empty() || !self.mantenedores.iter().all(|m| is_github_user(m)) {
            return err("mantenedores must be GitHub users.");
        }
        let detection = self
            .deteccion
            .carpetas
            .iter()
            .chain(&self.deteccion.ejecutables);
        if self.deteccion.carpetas.is_empty()
            && self.deteccion.ejecutables.is_empty()
            && self.deteccion.desinstalar.is_empty()
        {
            return err("no way to detect the app.");
        }
        for t in detection {
            Template::parse(t)?;
        }
        let apps = self.app_folders()?;
        if apps.is_empty() || self.limpiadores.is_empty() || self.limpiadores.len() > 10 {
            return err("carpetasApp and limpiadores are required (at most 10 cleaners).");
        }
        for c in &self.limpiadores {
            self.validate_cleaner(c, &apps, spec, promotable)?;
        }
        Ok(())
    }

    fn validate_cleaner(
        &self,
        c: &Cleaner,
        apps: &[Template],
        spec: &BlacklistNeverSpec,
        promotable: &[&str],
    ) -> Result<(), String> {
        let bad = |m: &str| Err(format!("{}: {m}", c.id));
        if !is_slug(&c.id) || !(c.id == self.id || c.id.starts_with(&format!("{}-", self.id))) {
            return bad("the id must be a slug that starts with the id of the app.");
        }
        if c.nombre != key(&c.id, "name")
            || c.que_se_pierde != key(&c.id, "loses")
            || c.evidencia.texto != key(&c.id, "evidence")
        {
            return bad("texts must be the keys [[community.<id>.name|loses|evidence]].");
        }
        if c.nivel == SafetyLevel::Nunca {
            return bad("the level `nunca` cannot be used.");
        }
        let promoted = c
            .promovido_por
            .as_ref()
            .is_some_and(|p| self.mantenedores.contains(p))
            && promotable.contains(&c.id.as_str());
        if (c.nivel == SafetyLevel::Seguro) != promoted {
            return bad(
                "`seguro` needs promovidoPor (a maintainer) and promovidoPor needs `seguro`.",
            );
        }
        if c.rutas.is_empty() || c.rutas.len() > 8 || c.procesos.len() > 8 {
            return bad("between 1 and 8 routes, at most 8 processes.");
        }
        if !c.procesos.iter().all(|p| is_process(p)) {
            return bad("procesos must be `name.exe`.");
        }
        for r in &c.rutas {
            let route = Template::parse(r)?;
            if !apps.iter().any(|a| route.strictly_inside(a)) {
                return bad(&format!("{r} is not inside the folder of the app."));
            }
            check_never_list(&route, spec).map_err(|e| format!("{}: {e}", c.id))?;
        }
        let e = &c.evidencia;
        if !is_date(&e.fecha) || e.url.as_deref().is_some_and(|u| !u.starts_with("https://")) {
            return bad("evidence needs a date (YYYY-MM-DD) and an https url.");
        }
        let todo = c
            .todo
            .as_deref()
            .is_some_and(|t| t.starts_with("TODO: verificar"));
        match (c.enabled, todo) {
            (true, false) if c.todo.is_none() && !e.builds.is_empty() => Ok(()),
            (false, true) => Ok(()),
            _ => {
                bad("enabled needs evidencia.builds and no todo; disabled needs «TODO: verificar».")
            }
        }
    }

    pub fn app_folders(&self) -> Result<Vec<Template>, String> {
        self.carpetas_app
            .iter()
            .map(|t| {
                let t = Template::parse(t)?;
                t.check_as_app_folder()?;
                Ok(t)
            })
            .collect()
    }

    /// Is the app on this computer?
    pub fn is_installed(&self, env: &dyn Env) -> bool {
        let exists = |t: &str, dir: bool| {
            Template::parse(t)
                .ok()
                .and_then(|t| t.expand(env))
                .is_some_and(|p| if dir { p.is_dir() } else { p.is_file() })
        };
        self.deteccion.carpetas.iter().any(|t| exists(t, true))
            || self.deteccion.ejecutables.iter().any(|t| exists(t, false))
            || (!self.deteccion.desinstalar.is_empty() && {
                let names = env.uninstall_names();
                self.deteccion.desinstalar.iter().any(|d| {
                    let d = d.to_ascii_lowercase();
                    names.iter().any(|n| n.to_ascii_lowercase().starts_with(&d))
                })
            })
    }
}

/// The never-list and the critical protections, on a typical profile (the real path is checked
/// again when it is resolved).
pub(crate) fn check_never_list(route: &Template, spec: &BlacklistNeverSpec) -> Result<(), String> {
    struct Sample;
    impl Env for Sample {
        fn root(&self, name: &str) -> Option<PathBuf> {
            Some(PathBuf::from(match name {
                "APPDATA" => r"C:\Users\sample\AppData\Roaming",
                "TEMP" => r"C:\Users\sample\AppData\Local\Temp",
                _ => r"C:\Users\sample\AppData\Local",
            }))
        }
    }
    let path = route.expand(&Sample).ok_or("no sample path")?;
    crate::dev_cleaner::blacklist::validate_dev_target_path(&path, spec)
        .map_err(|v| format!("{} is in the never list: {}", route.display(), v.reason))
}

/// The files of the catalog, all of them valid and with ids that are unique across the catalog
/// and the rules of the application.
pub fn load_all() -> Result<Vec<CleanerFile>, String> {
    let base = DevRulesCatalog::load_embedded()?;
    let mut taken: HashSet<String> = base
        .rules
        .iter()
        .chain(&base.scheduled_rules)
        .chain(&base.gaming_rules)
        .map(|r| r.id.clone())
        .collect();
    let mut files = Vec::new();
    for (name, text) in EMBEDDED {
        let file: CleanerFile =
            serde_json::from_str(text).map_err(|e| format!("cleaners/apps/{name}.json: {e}"))?;
        if file.id != name {
            return Err(format!("cleaners/apps/{name}.json: id must be «{name}»."));
        }
        file.validate(&base.blacklist_never)?;
        for c in &file.limpiadores {
            if !taken.insert(c.id.clone()) {
                return Err(format!("duplicate cleaner id: {}", c.id));
            }
        }
        files.push(file);
    }
    Ok(files)
}

fn no_docker() -> DockerWslInfo {
    DockerWslInfo {
        docker_available: false,
        daemon_running: false,
        vhdx_notice: String::new(),
        compact_instructions: Vec::new(),
    }
}

/// An engine rule over folders that were already resolved and checked. Contents only, Recycle Bin.
pub fn engine_rule(
    id: String,
    nombre: String,
    loses: String,
    nivel: SafetyLevel,
    processes: Vec<String>,
    folders: &[PathBuf],
) -> DevRule {
    let folders: Vec<String> = folders
        .iter()
        .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string())
        .collect();
    DevRule {
        id,
        nombre,
        categoria: RuleCategory::Apps,
        tipo: RuleKind::CacheGlobal,
        ubicacion: RuleLocation {
            cli_query: None,
            env_fallback: folders.clone(),
            folder_patterns: Vec::new(),
            special_detector: Some("dir_contents".into()),
        },
        deteccion: RuleDetection::default(),
        nivel,
        metodo: RuleMethod {
            tipo: CleanMethodKind::Papelera,
            comando: None,
            fallback_borrado_si_sin_cli: false,
            allow_recycle_bin_option: true,
        },
        precondiciones: RulePreconditions {
            blocking_processes: processes,
            pre_commands: Vec::new(),
            requires_admin: false,
        },
        rutas_afectadas: folders,
        como_regenerar: loses,
        enabled: true,
        todo: None,
        fuentes: Vec::new(),
        verificado: None,
    }
}

/// `%ROOT%\...` for a checked folder, so the engine expands the variable itself: its own path
/// expansion copies the literal text byte by byte and breaks any non-ASCII character in it (the
/// value of the variable is inserted whole). `None`: the folder is not strictly inside one of the
/// roots, the root is not what the variable says, or the part after the root is not plain ASCII.
fn template_of(folder: &str, env: &dyn Env) -> Option<String> {
    let norm_folder = paths::norm(Path::new(folder));
    paths::ROOTS.iter().find_map(|name| {
        let declared = env.root(name)?;
        let real = std::fs::canonicalize(&declared).ok()?;
        let root = paths::norm(&real);
        if root != paths::norm(&declared)
            || norm_folder.len() <= root.len()
            || !norm_folder.starts_with(&root)
            || norm_folder.as_bytes()[root.len()] != b'\\'
        {
            return None;
        }
        let rel = folder.trim_end_matches('\\').get(root.len() + 1..)?;
        (rel.is_ascii() && !rel.contains('%') && !rel.is_empty())
            .then(|| format!("%{name}%\\{rel}"))
    })
}

/// The rule with its folders written as `%ROOT%\...` (see `template_of`) and how many folders
/// were left out because they cannot be written so (a non-ASCII name): never cleaned, the caller
/// says so.
pub fn portable_rule(mut rule: DevRule, env: &dyn Env) -> (DevRule, usize) {
    let all = std::mem::take(&mut rule.ubicacion.env_fallback);
    let kept: Vec<String> = all.iter().filter_map(|f| template_of(f, env)).collect();
    let skipped = all.len() - kept.len();
    rule.rutas_afectadas = kept.clone();
    rule.ubicacion.env_fallback = kept;
    (rule, skipped)
}

/// Folders of a route that exist, are inside the app folder and are not behind a link.
fn checked_folders(
    routes: &[String],
    apps: &[Template],
    env: &dyn Env,
    spec: &BlacklistNeverSpec,
) -> Vec<PathBuf> {
    routes
        .iter()
        .filter_map(|r| Template::parse(r).ok())
        .filter_map(|route| {
            let app = apps.iter().find(|a| route.strictly_inside(a))?;
            resolve_checked(&route, app, env)
        })
        .filter(|p| crate::dev_cleaner::blacklist::validate_dev_target_path(p, spec).is_ok())
        .collect()
}

/// The cleaners to offer on this computer: app installed, cleaner enabled, folder really there.
pub fn active_rules(
    files: &[CleanerFile],
    env: &dyn Env,
    spec: &BlacklistNeverSpec,
) -> Vec<DevRule> {
    let mut rules = Vec::new();
    for file in files.iter().filter(|f| f.is_installed(env)) {
        let Ok(apps) = file.app_folders() else {
            continue;
        };
        for c in file.limpiadores.iter().filter(|c| c.enabled) {
            let folders = checked_folders(&c.rutas, &apps, env, spec);
            if !folders.is_empty() {
                rules.push(engine_rule(
                    c.id.clone(),
                    c.nombre.clone(),
                    c.que_se_pierde.clone(),
                    c.nivel,
                    c.procesos.clone(),
                    &folders,
                ));
            }
        }
    }
    rules
}

/// Cleaners that are in the catalog but not offered, with their `TODO: verificar`.
pub fn disabled_ids(files: &[CleanerFile]) -> Vec<String> {
    files
        .iter()
        .flat_map(|f| &f.limpiadores)
        .filter(|c| !c.enabled)
        .map(|c| c.id.clone())
        .collect()
}

/// The Dev catalog with only these rules, for the existing resolver and plan.
pub fn catalog_with(rules: Vec<DevRule>) -> Result<DevRulesCatalog, String> {
    let mut catalog = DevRulesCatalog::load_embedded()?;
    catalog.rules = rules;
    catalog.validate()?;
    Ok(catalog)
}

/// Candidates of the rules. Never preselected: nothing here is promoted by default.
pub fn candidates(catalog: &DevRulesCatalog, runner: &dyn CommandRunner) -> Vec<DevCandidate> {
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
    for c in &mut out {
        c.preselected = false;
        c.blocking_processes_running =
            matching_blocking_processes(&c.blocking_processes_spec, &running);
    }
    out
}

/// Right before executing: every item must still be a folder of an active community rule, found
/// again now. The plan alone is not trusted.
pub fn recheck_plan(
    plan: &crate::dev_cleaner::schema::DevCleanupPlan,
    rules: &[DevRule],
) -> Result<(), String> {
    for item in &plan.items {
        let known = rules.iter().any(|r| {
            r.id == item.rule_id
                && r.ubicacion.env_fallback.iter().any(|f| {
                    crate::dev_cleaner::resolver::expand_env_vars(f)
                        .is_some_and(|p| paths::norm(&p) == paths::norm(Path::new(&item.path)))
                })
        });
        if !known || !item.delete_dir_contents_only {
            return Err("[[errors.community.changed]]".into());
        }
    }
    Ok(())
}

/// Candidate plus where its rule comes from.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityCandidate {
    #[serde(flatten)]
    pub candidate: DevCandidate,
    /// `[[community.origin.catalog]]` or `[[community.origin.winapp2]]`.
    pub origen: String,
}

pub fn origin_of(rule_id: &str) -> String {
    if rule_id.starts_with(winapp2::ID_PREFIX) {
        "[[community.origin.winapp2]]".into()
    } else {
        "[[community.origin.catalog]]".into()
    }
}

#[cfg(test)]
mod tests;
