//! Decides what a profile would clean right now. The preview and the execution share this one
//! function; execution only re-checks each item against the disk before deleting it.

use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_NONE, OPEN_EXISTING,
};

use crate::cleaner::guardrails::is_reparse_point;
use crate::deletion::fast_delete::TRASH_STAGING_DIR_NAME;
use crate::dev_cleaner::blacklist::{matches_simple_glob, validate_dev_target_path};
use crate::dev_cleaner::process::{matching_blocking_processes, CommandRunner};
use crate::dev_cleaner::resolver::{
    build_docker_wsl_info, measure_dir_no_reparse, resolve_non_project_rules,
};
use crate::dev_cleaner::schema::{
    BlacklistNeverSpec, CleanMethodKind, DevCandidate, DevCleanerConfig, DevRule, DevRulesCatalog,
    DevScanReport, RuleCategory, RuleKind, SafetyLevel,
};
use crate::gaming::cleaning;
use crate::protection::is_protected_default;
use crate::scanner::derived::volume_root_of_path;
use crate::scanner::model::{NodeFlags, NodeKind, ScanTree};

use super::profile::{CleanProfile, ProfileRule};
use super::recycle::{RecycleBin, RecycleEntry};
use super::rules::{RunMode, ScheduledCatalog};

const MAX_DEPTH: usize = 64;
const MAX_ITEMS_PER_RULE: usize = 20_000;
/// A trash job touched more recently may still belong to a deletion in progress.
const TRASH_MIN_AGE_SECS: i64 = 3600;
/// "Any age" for rules without an age filter.
const NO_CUTOFF: i64 = i64::MAX - 1;

#[derive(Debug, Clone)]
pub struct FsEntry {
    pub name: String,
    pub is_dir: bool,
    pub is_reparse: bool,
    pub size: u64,
    /// `i64::MAX` if unknown, so it never counts as old.
    pub mtime: i64,
}

/// Directory listing from the persistent index or from the disk.
pub trait FsView {
    /// `None` if the directory is unknown or cannot be read completely.
    fn list(&self, dir: &Path) -> Option<Vec<FsEntry>>;
}

pub struct DiskView;

impl FsView for DiskView {
    fn list(&self, dir: &Path) -> Option<Vec<FsEntry>> {
        use std::os::windows::fs::MetadataExt;
        if is_reparse_point(dir) {
            return None;
        }
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            let meta = std::fs::symlink_metadata(entry.path()).ok()?;
            out.push(FsEntry {
                name: entry.file_name().to_str()?.to_string(),
                is_dir: meta.is_dir(),
                is_reparse: meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0,
                size: meta.len(),
                mtime: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(i64::MAX, |d| d.as_secs() as i64),
            });
        }
        Some(out)
    }
}

/// The index where it knows the directory; the disk everywhere else.
pub struct IndexView<'a> {
    pub trees: Vec<&'a ScanTree>,
}

impl FsView for IndexView<'_> {
    fn list(&self, dir: &Path) -> Option<Vec<FsEntry>> {
        let known = self.trees.iter().find_map(|t| {
            dir.starts_with(&t.root_path)
                .then(|| t.find_node_by_path(dir).map(|id| (*t, id)))
                .flatten()
        });
        let Some((tree, id)) = known else {
            return DiskView.list(dir);
        };
        if tree.kind_of(id) != NodeKind::Dir {
            return None;
        }
        let hidden = NodeFlags::TOMBSTONE | NodeFlags::OPTIMISTIC_HIDDEN;
        Some(
            tree.children_iter(id)
                .filter(|c| !tree.flags_of(*c).intersects(hidden))
                .map(|c| {
                    let kind = tree.kind_of(c);
                    let mtime = tree.last_write_ts_of(c);
                    FsEntry {
                        name: tree.node_name(c).to_string(),
                        is_dir: kind == NodeKind::Dir,
                        is_reparse: !matches!(kind, NodeKind::Dir | NodeKind::File),
                        size: tree.allocated_size[c as usize],
                        mtime: if mtime > 0 { mtime } else { i64::MAX },
                    }
                })
                .collect(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub path: PathBuf,
    pub bytes: u64,
    pub files: u64,
    pub newest: i64,
}

/// Names the `nunca` list protects anywhere, so a folder that holds one is never removed whole.
fn is_never_name(name: &str, spec: &BlacklistNeverSpec) -> bool {
    let low = name.to_ascii_lowercase();
    spec.exact_names
        .iter()
        .chain(&spec.glob_patterns)
        .any(|p| matches_simple_glob(&p.to_ascii_lowercase(), &low))
        || spec
            .db_dir_names
            .iter()
            .any(|d| d.eq_ignore_ascii_case(name))
}

struct Walk<'a> {
    view: &'a dyn FsView,
    cutoff: i64,
    in_use: &'a dyn Fn(&Path) -> bool,
    spec: &'a BlacklistNeverSpec,
}

enum Verdict {
    /// Everything below qualifies: the folder can go as one item.
    Whole(Piece),
    /// Only these parts qualify.
    Parts(Vec<Piece>),
}

impl Walk<'_> {
    fn entry(&self, path: PathBuf, e: &FsEntry, depth: usize) -> Verdict {
        if e.is_reparse || is_never_name(&e.name, self.spec) {
            return Verdict::Parts(Vec::new());
        }
        if e.is_dir {
            return self.dir(path, e.mtime, depth);
        }
        if e.mtime > self.cutoff || (self.in_use)(&path) {
            return Verdict::Parts(Vec::new());
        }
        Verdict::Whole(Piece {
            path,
            bytes: e.size,
            files: 1,
            newest: e.mtime,
        })
    }

    fn dir(&self, path: PathBuf, own_mtime: i64, depth: usize) -> Verdict {
        if depth >= MAX_DEPTH {
            return Verdict::Parts(Vec::new());
        }
        let Some(children) = self.view.list(&path) else {
            return Verdict::Parts(Vec::new());
        };
        // A repository is work, wherever it lives.
        if children.iter().any(|c| c.name.eq_ignore_ascii_case(".git")) {
            return Verdict::Parts(Vec::new());
        }
        let mut pieces = Vec::new();
        let mut whole = !children.is_empty() || own_mtime <= self.cutoff;
        for c in &children {
            match self.entry(path.join(&c.name), c, depth + 1) {
                Verdict::Whole(p) => pieces.push(p),
                Verdict::Parts(mut ps) => {
                    whole = false;
                    pieces.append(&mut ps);
                }
            }
        }
        if whole {
            return Verdict::Whole(Piece {
                path,
                bytes: pieces.iter().map(|p| p.bytes).sum(),
                files: pieces.iter().map(|p| p.files).sum(),
                newest: pieces.iter().map(|p| p.newest).max().unwrap_or(own_mtime),
            });
        }
        Verdict::Parts(pieces)
    }
}

/// Largest deletable parts inside `root` (never `root` itself): files, or whole folders, with
/// nothing modified after `cutoff`, nothing in use, no links and no protected names.
pub fn collect_aged(
    view: &dyn FsView,
    root: &Path,
    cutoff: i64,
    in_use: &dyn Fn(&Path) -> bool,
    spec: &BlacklistNeverSpec,
) -> Vec<Piece> {
    let walk = Walk {
        view,
        cutoff,
        in_use,
        spec,
    };
    let mut out = Vec::new();
    for c in view.list(root).unwrap_or_default() {
        match walk.entry(root.join(&c.name), &c, 1) {
            Verdict::Whole(p) => out.push(p),
            Verdict::Parts(mut ps) => out.append(&mut ps),
        }
    }
    out
}

/// Same criteria applied on the disk to one path, right before deleting it. With `whole_only`,
/// a folder that no longer qualifies entirely yields nothing.
pub fn recheck_path(
    path: &Path,
    cutoff: i64,
    whole_only: bool,
    in_use: &dyn Fn(&Path) -> bool,
    spec: &BlacklistNeverSpec,
) -> Vec<Piece> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
    else {
        return Vec::new();
    };
    let Some(entry) = DiskView
        .list(parent)
        .and_then(|l| l.into_iter().find(|e| e.name.eq_ignore_ascii_case(name)))
    else {
        return Vec::new();
    };
    let walk = Walk {
        view: &DiskView,
        cutoff,
        in_use,
        spec,
    };
    match walk.entry(path.to_path_buf(), &entry, 1) {
        Verdict::Whole(p) => vec![p],
        Verdict::Parts(_) if whole_only => Vec::new(),
        Verdict::Parts(ps) => ps,
    }
}

/// True if another process holds the file, or if it cannot be opened for deletion.
pub fn file_in_use(path: &Path) -> bool {
    let wide: Vec<u16> = format!(r"\\?\{}", path.display())
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    match unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            DELETE.0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
    } {
        Ok(h) => {
            unsafe {
                let _ = CloseHandle(h);
            }
            false
        }
        Err(_) => true,
    }
}

#[derive(Debug, Clone)]
pub enum ItemKind {
    /// Deleted through the Dev cleanup pipeline after `recheck_path`.
    Aged {
        cutoff: i64,
        whole_only: bool,
    },
    /// Run as is through the Dev cleanup pipeline (official command or whole cache).
    Pipeline,
    Recycle(RecycleEntry),
    /// Folder already staged for deletion.
    TrashJob,
}

#[derive(Debug, Clone)]
pub struct EvalItem {
    pub kind: ItemKind,
    pub candidate: DevCandidate,
    /// The size is a ceiling: the tool decides what it prunes.
    pub upper_bound: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RulePreview {
    pub rule_id: String,
    pub nombre: String,
    pub categoria: String,
    pub nivel: Option<SafetyLevel>,
    pub items: usize,
    pub bytes: u64,
    pub upper_bound: bool,
    /// Why the rule would not run now; `None` if it would.
    pub skipped: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Evaluation {
    pub rules: Vec<RulePreview>,
    pub items: Vec<EvalItem>,
    pub review_bytes: u64,
}

impl Evaluation {
    /// Estimate without the ceilings, which are not a prediction.
    pub fn estimated_bytes(&self) -> u64 {
        self.items
            .iter()
            .filter(|i| !i.upper_bound)
            .map(|i| i.candidate.size_bytes)
            .sum()
    }
}

#[derive(Debug, Clone)]
pub struct DriveSpace {
    pub root: String,
    pub total: u64,
    pub free: u64,
}

pub struct EvalDeps<'a> {
    pub catalog: &'a ScheduledCatalog,
    pub view: &'a dyn FsView,
    pub dev_config: DevCleanerConfig,
    /// Existing Dev cleanup analysis (`scan_dev_cleanup_from_trees`).
    pub report: &'a dyn Fn(&DevCleanerConfig) -> Result<DevScanReport, String>,
    pub runner: &'a dyn CommandRunner,
    pub recycle: &'a dyn RecycleBin,
    pub expand: &'a dyn Fn(&str) -> Option<PathBuf>,
    pub drives: Vec<DriveSpace>,
    /// Steam folder, for the gaming rules.
    pub steam_root: Option<PathBuf>,
    pub now_ts: i64,
}

/// Drives the profile may clean now, after its own list and the free-space condition.
pub fn allowed_drives(profile: &CleanProfile, drives: &[DriveSpace]) -> Vec<String> {
    drives
        .iter()
        .filter(|d| profile.applies_to_drive(&d.root))
        .filter(|d| match profile.condiciones.espacio_libre_menor_pct {
            Some(pct) => d.total > 0 && d.free.saturating_mul(100) / d.total < u64::from(pct),
            None => true,
        })
        .map(|d| d.root.clone())
        .collect()
}

fn candidate_for(rule: &DevRule, path: &Path, bytes: u64, files: u64, ts: i64) -> DevCandidate {
    let shown = path.to_string_lossy().into_owned();
    DevCandidate {
        id: format!("{}:{shown}", rule.id),
        rule_id: rule.id.clone(),
        nombre: rule.nombre.clone(),
        categoria: rule.categoria,
        tipo: rule.tipo,
        nivel: rule.nivel,
        path: shown,
        extra_paths: Vec::new(),
        delete_dir_contents_only: false,
        project_name: None,
        project_root: None,
        project_age_days: None,
        no_git_repo: false,
        size_bytes: bytes,
        item_count: files,
        last_modified_ts: ts,
        method: rule.metodo.tipo,
        command: None,
        pre_commands: Vec::new(),
        allow_recycle_bin_option: false,
        requires_admin: rule.precondiciones.requires_admin,
        blocking_processes_running: Vec::new(),
        blocking_processes_spec: rule.precondiciones.blocking_processes.clone(),
        warning: None,
        blocked_reason: None,
        como_regenerar: rule.como_regenerar.clone(),
        preselected: false,
    }
}

/// Inputs shared by the resolution of one rule.
struct RuleCtx<'a> {
    deps: &'a EvalDeps<'a>,
    rule: &'a DevRule,
    drives: &'a [String],
    age_hours: Option<u32>,
    cutoff: i64,
}

impl RuleCtx<'_> {
    fn spec(&self) -> &BlacklistNeverSpec {
        &self.deps.catalog.catalog.blacklist_never
    }

    fn has_drive(&self, root: &str) -> bool {
        self.drives.iter().any(|d| d.eq_ignore_ascii_case(root))
    }

    fn drive_ok(&self, path: &Path) -> bool {
        volume_root_of_path(path).is_some_and(|v| self.has_drive(&v))
    }

    fn system_drive_ok(&self) -> bool {
        (self.deps.expand)("%SystemDrive%")
            .is_some_and(|p| self.has_drive(&format!("{}\\", p.to_string_lossy())))
    }

    fn roots(&self) -> Vec<PathBuf> {
        self.rule
            .ubicacion
            .env_fallback
            .iter()
            .filter_map(|t| (self.deps.expand)(t))
            .collect()
    }

    fn push_aged(&self, p: Piece, whole_only: bool, out: &mut Vec<EvalItem>) {
        if out.len() < MAX_ITEMS_PER_RULE && validate_dev_target_path(&p.path, self.spec()).is_ok()
        {
            out.push(EvalItem {
                kind: ItemKind::Aged {
                    cutoff: self.cutoff,
                    whole_only,
                },
                candidate: candidate_for(self.rule, &p.path, p.bytes, p.files, p.newest),
                upper_bound: false,
            });
        }
    }

    fn aged_contents(&self, roots: &[PathBuf]) -> Vec<EvalItem> {
        let mut out = Vec::new();
        for root in roots.iter().filter(|r| self.drive_ok(r)) {
            for p in collect_aged(self.deps.view, root, self.cutoff, &|_| false, self.spec()) {
                self.push_aged(p, false, &mut out);
            }
        }
        out
    }

    fn ide_log_roots(&self) -> Vec<PathBuf> {
        let mut roots = self.roots();
        if let Some(local) = (self.deps.expand)("%LOCALAPPDATA%") {
            let view = self.deps.view;
            roots.extend(sub_dirs(view, &local.join("JetBrains"), "", "log"));
            roots.extend(sub_dirs(
                view,
                &local.join("Google"),
                "AndroidStudio",
                "log",
            ));
        }
        roots
    }

    /// Gradle entries whose last use can be told from the disk: `build-cache-1` (Gradle updates
    /// the modification time on every hit) and the per-version folders (Gradle writes in them on
    /// every build). `modules-2` and other shared caches keep their access dates in a private
    /// journal, so they are left alone.
    /// TODO: verificar que todas las versiones de Gradle mantienen este comportamiento.
    fn gradle_entries(&self, base: &Path) -> Vec<EvalItem> {
        let walk = Walk {
            view: self.deps.view,
            cutoff: self.cutoff,
            in_use: &|_| false,
            spec: self.spec(),
        };
        let mut out = Vec::new();
        for e in self.deps.view.list(base).unwrap_or_default() {
            if !e.is_dir || e.is_reparse {
                continue;
            }
            let path = base.join(&e.name);
            if e.name.eq_ignore_ascii_case("build-cache-1") {
                for p in collect_aged(self.deps.view, &path, self.cutoff, &|_| false, self.spec()) {
                    // Gradle's own bookkeeping stays.
                    let name = p.path.file_name().unwrap_or_default().to_string_lossy();
                    if !name.ends_with(".lock") && name != "gc.properties" {
                        self.push_aged(p, false, &mut out);
                    }
                }
            } else if is_gradle_version(&e.name) {
                // All or nothing: half a version folder is of no use to Gradle.
                if let Verdict::Whole(p) = walk.entry(path, &e, 1) {
                    self.push_aged(p, true, &mut out);
                }
            }
        }
        out
    }

    fn trash_jobs(&self) -> Vec<EvalItem> {
        let mut out = Vec::new();
        for root in self.drives {
            let trash = Path::new(root).join(TRASH_STAGING_DIR_NAME);
            // Always from the disk: the index hides staged folders.
            for e in DiskView.list(&trash).unwrap_or_default() {
                if e.is_reparse
                    || !e.is_dir
                    || uuid::Uuid::parse_str(&e.name).is_err()
                    || e.mtime > self.deps.now_ts - TRASH_MIN_AGE_SECS
                {
                    continue;
                }
                let path = trash.join(&e.name);
                let (bytes, files, ts) = measure_dir_no_reparse(&path);
                out.push(EvalItem {
                    kind: ItemKind::TrashJob,
                    candidate: candidate_for(self.rule, &path, bytes, files, ts),
                    upper_bound: false,
                });
            }
        }
        out
    }

    fn recycle_entries(&self) -> Result<Vec<EvalItem>, String> {
        Ok(self
            .deps
            .recycle
            .list()?
            .into_iter()
            .filter(|e| e.deleted_ts > 0 && e.deleted_ts <= self.cutoff)
            .filter(|e| self.drive_ok(&e.original_path))
            .filter(|e| !is_protected_default(&e.original_path).protected)
            .map(|e| EvalItem {
                candidate: candidate_for(self.rule, &e.original_path, e.bytes, 1, e.deleted_ts),
                kind: ItemKind::Recycle(e),
                upper_bound: false,
            })
            .collect())
    }

    fn docker(&self) -> Result<Vec<EvalItem>, String> {
        if !self.system_drive_ok() {
            return Ok(Vec::new());
        }
        let info = build_docker_wsl_info(self.deps.runner);
        if !info.docker_available || !info.daemon_running {
            return Err("[[scheduled.skip.dockerOff]]".to_string());
        }
        let found = resolve_non_project_rules(
            std::slice::from_ref(self.rule),
            self.spec(),
            &HashSet::new(),
            &HashSet::new(),
            self.deps.runner,
            &info,
            &mut Vec::new(),
        );
        Ok(found
            .into_iter()
            .filter(|c| c.blocked_reason.is_none())
            .map(pipeline_item)
            .collect())
    }

    /// Each Gradle log is dated and checked on its own.
    fn daemon_logs(&self, found: &[DevCandidate]) -> Vec<EvalItem> {
        found
            .iter()
            .flat_map(|c| std::iter::once(&c.path).chain(&c.extra_paths))
            .map(PathBuf::from)
            .filter_map(|p| {
                let (bytes, files, ts) = measure_dir_no_reparse(&p);
                (files > 0 && ts <= self.cutoff).then(|| EvalItem {
                    kind: ItemKind::Aged {
                        cutoff: self.cutoff,
                        whole_only: false,
                    },
                    candidate: candidate_for(self.rule, &p, bytes, files, ts),
                    upper_bound: false,
                })
            })
            .collect()
    }

    fn is_recent(&self, c: &DevCandidate) -> bool {
        match (self.age_hours, c.project_age_days) {
            (None, _) => false,
            (Some(h), Some(days)) => days < u64::from(h).div_ceil(24),
            (Some(_), None) => c.last_modified_ts > self.cutoff,
        }
    }

    /// Gaming rules are not in the analysis: they are resolved as in the Gaming section.
    fn gaming_items(&self) -> Result<Vec<EvalItem>, String> {
        let only_this = DevRulesCatalog {
            schema_version: self.deps.catalog.catalog.schema_version,
            blacklist_never: self.deps.catalog.catalog.blacklist_never.clone(),
            rules: vec![self.rule.clone()],
            scheduled_rules: Vec::new(),
            gaming_rules: Vec::new(),
        };
        self.found_items(&cleaning::candidates(
            &only_this,
            self.deps.runner,
            self.deps.steam_root.as_deref(),
        ))
    }

    /// Candidates of the existing analysis that belong to the rule.
    fn found_items(&self, candidates: &[DevCandidate]) -> Result<Vec<EvalItem>, String> {
        let mut found = Vec::new();
        let mut reason = None;
        for c in candidates.iter().filter(|c| c.rule_id == self.rule.id) {
            if let Some(r) = &c.blocked_reason {
                reason = Some(r.clone());
            } else if c.method != self.rule.metodo.tipo {
                // Without its official tool the manual flow deletes the whole cache instead.
                reason = Some("[[scheduled.skip.toolMissing]]".to_string());
            } else if !c.path.contains(':') || self.drive_ok(Path::new(&c.path)) {
                found.push(c.clone());
            }
        }
        let items: Vec<EvalItem> =
            if self.rule.ubicacion.special_detector.as_deref() == Some("gradle_daemon_logs") {
                self.daemon_logs(&found)
            } else {
                found
                    .into_iter()
                    .filter(|c| !self.is_recent(c))
                    .map(pipeline_item)
                    .collect()
            };
        match reason {
            Some(r) if items.is_empty() => Err(r),
            _ => Ok(items),
        }
    }

    fn items(&self, report: Option<&DevScanReport>) -> Result<Vec<EvalItem>, String> {
        match self.rule.ubicacion.special_detector.as_deref() {
            Some("dir_contents") => Ok(self.aged_contents(&self.roots())),
            Some("ide_logs") => Ok(self.aged_contents(&self.ide_log_roots())),
            Some("gradle_prune") => Ok(self
                .roots()
                .iter()
                .filter(|b| self.drive_ok(b))
                .flat_map(|b| self.gradle_entries(b))
                .collect()),
            Some("trash_pending") => Ok(self.trash_jobs()),
            Some("recycle_aged") => self.recycle_entries(),
            Some(d) if d.starts_with("docker_") => self.docker(),
            // DISM has no size to measure: it always applies when the user promoted it.
            Some("dism_cleanup") => {
                if !self.system_drive_ok() {
                    return Ok(Vec::new());
                }
                let target = Path::new(crate::dev_cleaner::resolver::WINSXS_TARGET);
                let mut c = candidate_for(self.rule, target, 0, 1, 0);
                c.command = self.rule.metodo.comando.clone();
                Ok(vec![pipeline_item(c)])
            }
            _ if self.rule.categoria == RuleCategory::Gaming => self.gaming_items(),
            _ => self.found_items(
                &report
                    .ok_or("[[scheduled.skip.analysisFailed]]")?
                    .candidates,
            ),
        }
    }
}

/// Subfolders of `base` whose name starts with `prefix`, with `leaf` appended.
fn sub_dirs(view: &dyn FsView, base: &Path, prefix: &str, leaf: &str) -> Vec<PathBuf> {
    view.list(base)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| {
            e.is_dir
                && !e.is_reparse
                && e.name
                    .get(..prefix.len())
                    .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        })
        .map(|e| base.join(e.name).join(leaf))
        .collect()
}

fn is_gradle_version(name: &str) -> bool {
    let mut parts = name.split('.');
    let numeric =
        |s: Option<&str>| s.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
    numeric(parts.next()) && numeric(parts.next())
}

fn pipeline_item(mut candidate: DevCandidate) -> EvalItem {
    // Pre-commands stop processes (`gradle --stop`): an unattended run never does that.
    candidate.pre_commands.clear();
    EvalItem {
        kind: ItemKind::Pipeline,
        upper_bound: candidate.method == CleanMethodKind::ComandoOficial,
        candidate,
    }
}

/// Runs the existing analysis restricted to `wanted` rules.
fn run_report(
    deps: &EvalDeps,
    wanted: &HashSet<String>,
    min_days: u64,
) -> Result<DevScanReport, String> {
    let mut config = deps.dev_config.clone();
    config.min_project_age_days = min_days;
    for r in deps.catalog.rules() {
        if !wanted.contains(&r.id) {
            config.disabled_rule_ids.push(r.id.clone());
        }
    }
    (deps.report)(&config)
}

pub fn evaluate_profile(profile: &CleanProfile, mode: RunMode, deps: &EvalDeps) -> Evaluation {
    let mut out = Evaluation::default();
    let drives = allowed_drives(profile, &deps.drives);
    let running = deps.runner.running_processes();
    let gated: Vec<(&ProfileRule, Result<&DevRule, &'static str>)> = profile
        .reglas
        .iter()
        .map(|pr| (pr, deps.catalog.automatic_gate(pr, mode)))
        .collect();

    let mut min_days = deps.dev_config.min_project_age_days;
    let mut wanted: HashSet<String> = deps
        .catalog
        .rules()
        .filter(|r| r.nivel == SafetyLevel::Revisar && !r.precondiciones.requires_admin)
        .map(|r| r.id.clone())
        .collect();
    let mut automatic: HashSet<&str> = HashSet::new();
    for (pr, gate) in &gated {
        let Ok(rule) = gate else { continue };
        wanted.insert(rule.id.clone());
        automatic.insert(rule.id.as_str());
        if rule.tipo == RuleKind::ArtefactoProyecto {
            if let Some(h) = deps.catalog.effective_age_hours(rule, pr) {
                min_days = min_days.min(u64::from(h) / 24);
            }
        }
    }
    let report = (mode == RunMode::User && !drives.is_empty())
        .then(|| run_report(deps, &wanted, min_days).ok())
        .flatten();

    if let Some(r) = &report {
        out.review_bytes = r
            .candidates
            .iter()
            .filter(|c| !automatic.contains(c.rule_id.as_str()) && c.blocked_reason.is_none())
            .filter(|c| {
                deps.catalog
                    .get(&c.rule_id)
                    .is_some_and(|rule| rule.nivel == SafetyLevel::Revisar)
            })
            .filter(|c| {
                c.project_age_days
                    .is_none_or(|d| d >= deps.dev_config.min_project_age_days)
            })
            .map(|c| c.size_bytes)
            .sum();
    }

    for (pr, gate) in gated {
        let known = deps.catalog.get(&pr.rule_id);
        let mut preview = RulePreview {
            rule_id: pr.rule_id.clone(),
            nombre: known.map_or_else(|| pr.rule_id.clone(), |r| r.nombre.clone()),
            categoria: known.map_or_else(String::new, |r| format!("{:?}", r.categoria)),
            nivel: known.map(|r| r.nivel),
            items: 0,
            bytes: 0,
            upper_bound: false,
            skipped: None,
        };
        let result = gate.map_err(str::to_string).and_then(|rule| {
            if deps.dev_config.disabled_rule_ids.contains(&rule.id) {
                return Err("[[scheduled.skip.ruleDisabled]]".to_string());
            }
            if drives.is_empty() {
                return Err("[[scheduled.skip.noDrive]]".to_string());
            }
            let blocking =
                matching_blocking_processes(&rule.precondiciones.blocking_processes, &running);
            if !blocking.is_empty() {
                return Err(crate::msg!(
                    "scheduled.skip.process",
                    processes = blocking.join(", ")
                ));
            }
            let age_hours = deps.catalog.effective_age_hours(rule, pr);
            let ctx = RuleCtx {
                deps,
                rule,
                drives: &drives,
                age_hours,
                cutoff: age_hours.map_or(NO_CUTOFF, |h| deps.now_ts - i64::from(h) * 3600),
            };
            let items = ctx.items(report.as_ref())?;
            let total: u64 = items.iter().map(|i| i.candidate.size_bytes).sum();
            if let Some(mb) = pr.umbral_mb {
                if total < mb.saturating_mul(1024 * 1024) {
                    return Err(crate::msg!("scheduled.skip.belowThreshold", mb = mb));
                }
            }
            if items.is_empty() {
                return Err("[[scheduled.skip.nothing]]".to_string());
            }
            Ok(items)
        });
        match result {
            Ok(items) => {
                preview.items = items.len();
                preview.bytes = items.iter().map(|i| i.candidate.size_bytes).sum();
                preview.upper_bound = items.iter().any(|i| i.upper_bound);
                out.items.extend(items);
            }
            Err(reason) => preview.skipped = Some(reason),
        }
        out.rules.push(preview);
    }
    out
}
