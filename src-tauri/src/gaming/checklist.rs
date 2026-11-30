//! "Fresh install for gaming": steps, what the user marked, and the export.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::msg;

use super::catalog::{GamingCatalog, Step};
use super::hardware::SystemProbe;
use super::settings::{state_of, OfferedAction, Readings, SettingsReport, StateValue};
use crate::dev_cleaner::schema::{Source, SourceKind};
use crate::storage::app_data_dir;

pub const DEFAULT_UNPLAYED_DAYS: u32 = 90;
/// The clock can move a little between marking a step and reading the start of Windows.
const CLOCK_SLACK: i64 = 5;

/// What the Gaming section remembers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamingStore {
    #[serde(default = "default_days")]
    pub dias_sin_jugar: u32,
    /// Step id and when it was marked (Unix seconds).
    #[serde(default)]
    pub marcados: BTreeMap<String, i64>,
}

fn default_days() -> u32 {
    DEFAULT_UNPLAYED_DAYS
}

impl Default for GamingStore {
    fn default() -> Self {
        Self {
            dias_sin_jugar: DEFAULT_UNPLAYED_DAYS,
            marcados: BTreeMap::new(),
        }
    }
}

pub fn store_path() -> PathBuf {
    app_data_dir().join("gaming.json")
}

impl GamingStore {
    /// A missing file is an empty list; an unreadable one is an error, never a silent reset.
    pub fn load(path: &Path) -> Result<Self, String> {
        match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|e| crate::msg!("errors.gaming.progressRead", e = e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(crate::msg!("errors.gaming.progressRead", e = e)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn set_days(&mut self, days: u32) -> Result<(), String> {
        if !(1..=3650).contains(&days) {
            return Err("[[errors.gaming.invalidDays]]".into());
        }
        self.dias_sin_jugar = days;
        Ok(())
    }

    pub fn mark(
        &mut self,
        catalog: &GamingCatalog,
        step: &str,
        done: bool,
        now: i64,
    ) -> Result<(), String> {
        if !catalog.checklist.iter().any(|s| s.id == step && s.enabled) {
            return Err("[[errors.gaming.noStep]]".into());
        }
        if done {
            self.marcados.entry(step.to_string()).or_insert(now);
        } else {
            self.marcados.remove(step);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepStatus {
    Pendiente,
    /// Marked, but Windows has not started again since.
    PendienteReinicio,
    Hecho,
    /// The app read the state by itself.
    Detectado,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepView {
    #[serde(flatten)]
    pub step: Step,
    pub estado: StepStatus,
    /// Card id whose actions the step offers.
    pub acciones: Vec<OfferedAction>,
    pub fuentes_detalle: Vec<Source>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistView {
    pub pasos: Vec<StepView>,
    /// Optional steps do not count.
    pub hechos: usize,
    pub total: usize,
}

fn status(step: &Step, marked_at: Option<i64>, boot: i64, detected: bool) -> StepStatus {
    match marked_at {
        Some(at) if step.reinicio && boot <= at + CLOCK_SLACK => StepStatus::PendienteReinicio,
        Some(_) => StepStatus::Hecho,
        None if detected => StepStatus::Detectado,
        None => StepStatus::Pendiente,
    }
}

pub fn view(
    catalog: &GamingCatalog,
    store: &GamingStore,
    probe: &dyn SystemProbe,
    settings: &SettingsReport,
) -> ChecklistView {
    let readings = Readings::take(probe);
    let boot = probe.boot_time();
    let pasos: Vec<StepView> = catalog
        .checklist
        .iter()
        .filter(|s| s.enabled)
        .map(|s| {
            let card = s
                .ajuste
                .as_ref()
                .and_then(|id| catalog.ajustes.iter().find(|c| &c.id == id));
            let detected = s.autodetecta
                && card.is_some_and(|c| {
                    state_of(c.estado_metodo, probe, &readings).valor == StateValue::Activado
                });
            StepView {
                estado: status(s, store.marcados.get(&s.id).copied(), boot, detected),
                acciones: settings
                    .tarjetas
                    .iter()
                    .find(|c| Some(&c.card.id) == s.ajuste.as_ref())
                    .map(|c| c.acciones_activas.clone())
                    .unwrap_or_default(),
                fuentes_detalle: catalog.sources(&s.fuentes),
                step: s.clone(),
            }
        })
        .collect();
    let required = || pasos.iter().filter(|p| !p.step.opcional);
    let hechos = required()
        .filter(|p| matches!(p.estado, StepStatus::Hecho | StepStatus::Detectado))
        .count();
    let total = required().count();
    ChecklistView {
        hechos,
        total,
        pasos,
    }
}

pub fn to_markdown(view: &ChecklistView, date: &str) -> String {
    let mut out = format!(
        "# [[gaming.export.title]]\n\n{}\n",
        msg!(
            "gaming.export.intro",
            date = date,
            done = view.hechos,
            total = view.total
        )
    );
    for (i, p) in view.pasos.iter().enumerate() {
        let text = &p.step.explicacion;
        let (mark, text) = match p.estado {
            StepStatus::Hecho => ("x", text.clone()),
            StepStatus::Detectado => ("x", msg!("gaming.export.detected", text = text)),
            StepStatus::PendienteReinicio => (" ", msg!("gaming.export.restart", text = text)),
            StepStatus::Pendiente => (" ", text.clone()),
        };
        let title = if p.step.opcional {
            msg!("gaming.export.optional", title = p.step.titulo)
        } else {
            p.step.titulo.clone()
        };
        out.push_str(&format!("\n## {}. {title}\n\n- [{mark}] {text}\n", i + 1));
        for s in &p.fuentes_detalle {
            let source = match s.tipo {
                SourceKind::Oficial => {
                    msg!(
                        "gaming.export.sourceOfficial",
                        title = s.titulo,
                        url = s.url
                    )
                }
                SourceKind::Contraste => {
                    msg!(
                        "gaming.export.sourceCrossCheck",
                        title = s.titulo,
                        url = s.url
                    )
                }
            };
            out.push_str(&format!("- {source}\n"));
        }
    }
    crate::i18n::resolve(&out)
}

/// Writes a new file; never overwrites one that is already there.
pub fn export_to(dir: &Path, text: &str, date: &str) -> Result<PathBuf, String> {
    use std::io::Write;
    for n in 1..100 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let path = dir.join(format!("scancleaner-checklist-gaming-{date}{suffix}.md"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                return file
                    .write_all(text.as_bytes())
                    .map(|()| path)
                    .map_err(|e| e.to_string())
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(crate::msg!("errors.gaming.exportFailed", e = e)),
        }
    }
    Err("[[errors.gaming.tooManyExports]]".into())
}

#[cfg(test)]
mod tests {
    use super::super::hardware::tests::FakeProbe;
    use super::super::hardware::PowerMode;
    use super::super::settings::report;
    use super::super::vmp::VmpConflicts;
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn catalog() -> GamingCatalog {
        GamingCatalog::load().unwrap()
    }

    fn show(store: &GamingStore, probe: &FakeProbe) -> ChecklistView {
        let c = catalog();
        let settings = report(&c, probe, &VmpConflicts::default());
        view(&c, store, probe, &settings)
    }

    fn step(v: &ChecklistView, id: &str) -> StepStatus {
        v.pasos.iter().find(|p| p.step.id == id).unwrap().estado
    }

    fn marked(id: &str) -> GamingStore {
        let mut s = GamingStore::default();
        s.mark(&catalog(), id, true, NOW).unwrap();
        s
    }

    fn booted(boot: i64) -> FakeProbe {
        FakeProbe {
            boot,
            ..Default::default()
        }
    }

    #[test]
    fn progress_survives_closing_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("gaming.json");
        let mut store = marked("modo-juego");
        store.set_days(30).unwrap();
        store.save(&path).unwrap();
        assert_eq!(GamingStore::load(&path).unwrap(), store);
    }

    #[test]
    fn a_broken_file_is_reported_instead_of_reset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gaming.json");
        assert_eq!(GamingStore::load(&path).unwrap(), GamingStore::default());
        fs::write(&path, "{roto").unwrap();
        assert!(GamingStore::load(&path).is_err());
    }

    #[test]
    fn a_step_with_restart_waits_for_a_real_one() {
        let store = marked("driver-gpu");
        assert_eq!(
            step(&show(&store, &booted(NOW - 3600)), "driver-gpu"),
            StepStatus::PendienteReinicio
        );
        let after = show(&store, &booted(NOW + 60));
        assert_eq!(step(&after, "driver-gpu"), StepStatus::Hecho);
        assert_eq!(after.hechos, 1);
        assert_eq!(show(&store, &booted(NOW - 3600)).hechos, 0);
    }

    #[test]
    fn a_step_without_restart_is_done_at_once() {
        assert_eq!(
            step(&show(&marked("modo-juego"), &booted(0)), "modo-juego"),
            StepStatus::Hecho
        );
    }

    #[test]
    fn marking_again_does_not_undo_the_restart_already_made() {
        let mut store = marked("driver-gpu");
        store
            .mark(&catalog(), "driver-gpu", true, NOW + 999)
            .unwrap();
        assert_eq!(store.marcados["driver-gpu"], NOW);
    }

    #[test]
    fn the_app_marks_what_it_can_read() {
        let probe = FakeProbe {
            power: Ok(PowerMode::MaxPerformance),
            ..Default::default()
        };
        assert_eq!(
            step(&show(&GamingStore::default(), &probe), "modo-energia"),
            StepStatus::Detectado
        );
        assert_eq!(
            step(&show(&GamingStore::default(), &booted(0)), "modo-energia"),
            StepStatus::Pendiente
        );
    }

    #[test]
    fn optional_and_disabled_steps_do_not_count() {
        let v = show(&marked("avanzado"), &booted(NOW + 60));
        assert_eq!((v.hechos, v.total), (0, v.pasos.len() - 1));
        assert!(!v.pasos.iter().any(|p| p.step.id == "xbox-mode"));
        assert!(GamingStore::default()
            .mark(&catalog(), "xbox-mode", true, NOW)
            .is_err());
    }

    #[test]
    fn the_export_lists_every_step_with_its_sources() {
        let v = show(&marked("driver-gpu"), &booted(0));
        let md = to_markdown(&v, "2026-11-30");
        for p in &v.pasos {
            assert!(md.contains(&crate::i18n::resolve(&p.step.titulo)));
        }
        assert!(md.contains("restart pending"));
        assert!(md.contains("Source (official): [NVIDIA: driver downloads]"));
        assert!(!md.contains("[["));
    }

    #[test]
    fn an_export_never_overwrites_another() {
        let dir = tempfile::tempdir().unwrap();
        let a = export_to(dir.path(), "uno", "2026-11-30").unwrap();
        let b = export_to(dir.path(), "dos", "2026-11-30").unwrap();
        assert_ne!(a, b);
        assert_eq!(fs::read_to_string(a).unwrap(), "uno");
    }

    #[test]
    fn the_days_have_a_sane_range() {
        let mut s = GamingStore::default();
        assert_eq!(s.dias_sin_jugar, 90);
        assert!(s.set_days(0).is_err() && s.set_days(4000).is_err());
        assert!(s.set_days(365).is_ok());
    }
}
