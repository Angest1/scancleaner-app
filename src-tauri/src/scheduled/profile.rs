//! Scheduled cleanup profiles: model, defaults, validation and persistence.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::dev_cleaner::schema::SafetyLevel;
use crate::startup::normalize_drive_arg;
use crate::storage::app_data_dir;

use super::rules::ScheduledCatalog;

pub const DEFAULT_PROFILE_ID: &str = "mantenimiento-semanal";
pub const MAX_RULES: usize = 100;
pub const MAX_AGE_HOURS: u32 = 24 * 3650;
const MAX_PROFILES: usize = 20;
/// Retries of a run postponed by a game.
pub const MAX_RETRIES: u8 = 4;
const DEFAULT_RETRY_MIN: u16 = 30;

/// Day numbers follow the Task Scheduler: 0 = Sunday … 6 = Saturday.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Schedule {
    Diaria {
        hora: u8,
        minuto: u8,
    },
    Semanal {
        dias: Vec<u8>,
        hora: u8,
        minuto: u8,
    },
    Mensual {
        dia: u8,
        hora: u8,
        minuto: u8,
    },
    InicioSesion {
        #[serde(rename = "retrasoMin")]
        retraso_min: u16,
    },
    Inactividad,
}

impl Schedule {
    pub fn validate(&self) -> Result<(), String> {
        let time = |h: u8, m: u8| {
            if h < 24 && m < 60 {
                Ok(())
            } else {
                Err("Hora de programación no válida.".to_string())
            }
        };
        match self {
            Self::Diaria { hora, minuto } => time(*hora, *minuto),
            Self::Semanal { dias, hora, minuto } => {
                if dias.is_empty() || dias.iter().any(|d| *d > 6) {
                    return Err("Elige al menos un día de la semana.".to_string());
                }
                time(*hora, *minuto)
            }
            // Days 29 to 31 do not exist every month: the task would silently skip runs.
            Self::Mensual { dia, hora, minuto } => {
                if !(1..=28).contains(dia) {
                    return Err("El día del mes debe estar entre 1 y 28.".to_string());
                }
                time(*hora, *minuto)
            }
            Self::InicioSesion { retraso_min } => {
                if *retraso_min > 24 * 60 {
                    return Err("El retraso tras iniciar sesión es demasiado largo.".to_string());
                }
                Ok(())
            }
            Self::Inactividad => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conditions {
    pub solo_con_corriente: bool,
    pub detener_en_bateria: bool,
    pub solo_inactivo: bool,
    pub inactivo_min: u16,
    pub detener_fin_inactividad: bool,
    pub limite_min: u16,
    /// Cleans only the drives whose free space is below this percentage.
    #[serde(default)]
    pub espacio_libre_menor_pct: Option<u8>,
    /// Wait before trying again a run postponed by a game. The defaults are not written: the
    /// arguments of the elevated tasks that already exist must not change.
    #[serde(
        default = "default_retry_min",
        skip_serializing_if = "is_default_retry_min"
    )]
    pub reintento_min: u16,
    /// 0 = never try again.
    #[serde(
        default = "default_retries_max",
        skip_serializing_if = "is_default_retries_max"
    )]
    pub reintentos_max: u8,
}

fn default_retry_min() -> u16 {
    DEFAULT_RETRY_MIN
}

fn is_default_retry_min(value: &u16) -> bool {
    *value == DEFAULT_RETRY_MIN
}

fn default_retries_max() -> u8 {
    MAX_RETRIES
}

fn is_default_retries_max(value: &u8) -> bool {
    *value == MAX_RETRIES
}

impl Default for Conditions {
    fn default() -> Self {
        Self {
            solo_con_corriente: true,
            detener_en_bateria: true,
            solo_inactivo: true,
            inactivo_min: 10,
            detener_fin_inactividad: true,
            limite_min: 60,
            espacio_libre_menor_pct: None,
            reintento_min: DEFAULT_RETRY_MIN,
            reintentos_max: MAX_RETRIES,
        }
    }
}

impl Conditions {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=999).contains(&self.inactivo_min) {
            return Err("Los minutos de inactividad deben estar entre 1 y 999.".to_string());
        }
        if !(5..=24 * 60).contains(&self.limite_min) {
            return Err("El límite de duración debe estar entre 5 minutos y 24 horas.".to_string());
        }
        if self
            .espacio_libre_menor_pct
            .is_some_and(|p| !(1..=99).contains(&p))
        {
            return Err("El porcentaje de espacio libre debe estar entre 1 y 99.".to_string());
        }
        if !(5..=240).contains(&self.reintento_min) {
            return Err("La espera entre reintentos debe estar entre 5 y 240 minutos.".to_string());
        }
        if self.reintentos_max > MAX_RETRIES {
            return Err(format!(
                "Los reintentos no pueden ser más de {MAX_RETRIES}."
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRule {
    pub rule_id: String,
    #[serde(default)]
    pub antiguedad_min_horas: Option<u32>,
    /// The rule runs only if it would free at least this much.
    #[serde(default)]
    pub umbral_mb: Option<u64>,
    /// When the user promoted a `revisar` rule to automatic. Only
    /// [`ScheduledConfig::promote_rule`] sets it; saving a profile never does.
    #[serde(default)]
    pub promovida_en: Option<String>,
}

impl ProfileRule {
    pub fn new(rule_id: &str, antiguedad_min_horas: Option<u32>) -> Self {
        Self {
            rule_id: rule_id.to_string(),
            antiguedad_min_horas,
            umbral_mb: None,
            promovida_en: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum NotifyPolicy {
    Siempre,
    SiLiberaMas { mb: u64 },
    Nunca,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanProfile {
    pub id: String,
    pub nombre: String,
    pub activo: bool,
    /// The task stays registered but disabled.
    #[serde(default)]
    pub pausado: bool,
    /// The user asked for the separate elevated task of this profile.
    #[serde(default)]
    pub tarea_elevada: bool,
    pub programacion: Schedule,
    pub condiciones: Conditions,
    pub reglas: Vec<ProfileRule>,
    pub notificacion: NotifyPolicy,
    /// Drive roots (`C:\`). Empty means every fixed drive.
    #[serde(default)]
    pub unidades: Vec<String>,
}

impl CleanProfile {
    /// "Mantenimiento semanal": safe level only, pruning instead of emptying.
    pub fn default_weekly() -> Self {
        const DAY: u32 = 24;
        Self {
            id: DEFAULT_PROFILE_ID.to_string(),
            nombre: "Mantenimiento semanal".to_string(),
            activo: true,
            pausado: false,
            tarea_elevada: false,
            programacion: Schedule::Semanal {
                dias: vec![0],
                hora: 13,
                minuto: 0,
            },
            condiciones: Conditions::default(),
            reglas: vec![
                ProfileRule::new("sys-user-temp", Some(DAY)),
                ProfileRule::new("sys-crash-dumps", None),
                ProfileRule::new("sys-wer-user", None),
                ProfileRule::new("prog-papelera-antigua", Some(30 * DAY)),
                ProfileRule::new("prog-trash-pendiente", None),
                ProfileRule::new("node-pnpm-store", None),
                ProfileRule::new("prog-gradle-caches-poda", Some(30 * DAY)),
                ProfileRule::new("prog-docker-builder-poda", None),
                ProfileRule::new("android-gradle-daemon-logs", Some(14 * DAY)),
                ProfileRule::new("prog-ide-logs", Some(14 * DAY)),
            ],
            notificacion: NotifyPolicy::Siempre,
            unidades: Vec::new(),
        }
    }

    pub fn validate(&self, catalog: &ScheduledCatalog) -> Result<(), String> {
        if !is_valid_profile_id(&self.id) {
            return Err("Identificador de perfil no válido.".to_string());
        }
        let name = self.nombre.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err("El nombre del perfil debe tener entre 1 y 60 caracteres.".to_string());
        }
        self.programacion.validate()?;
        self.condiciones.validate()?;
        if self.reglas.len() > MAX_RULES {
            return Err("El perfil tiene demasiadas reglas.".to_string());
        }
        let mut seen = HashSet::new();
        for r in &self.reglas {
            if !seen.insert(r.rule_id.as_str()) {
                return Err(format!("Regla repetida en el perfil: {}", r.rule_id));
            }
            let rule = catalog
                .get(&r.rule_id)
                .ok_or_else(|| format!("Regla desconocida: {}", r.rule_id))?;
            if !catalog.is_schedulable(rule) {
                return Err(format!("La regla '{}' no se puede programar.", rule.nombre));
            }
            let min = catalog.min_age_hours(rule);
            if r.antiguedad_min_horas
                .is_some_and(|h| h < min || h > MAX_AGE_HOURS)
            {
                return Err(format!(
                    "La antigüedad de '{}' debe ser de al menos {min} h.",
                    rule.nombre
                ));
            }
        }
        for u in &self.unidades {
            if normalize_drive_arg(u).as_deref() != Some(u.as_str()) {
                return Err(format!("Unidad no válida: {u}"));
            }
        }
        Ok(())
    }

    pub fn applies_to_drive(&self, drive_root: &str) -> bool {
        self.unidades.is_empty()
            || self
                .unidades
                .iter()
                .any(|u| u.eq_ignore_ascii_case(drive_root))
    }
}

pub use crate::startup::is_valid_profile_id;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledConfig {
    pub schema_version: u32,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub profiles: Vec<CleanProfile>,
    /// Random value a toast must carry to pause: a web page that opens the app's URL scheme
    /// does not know it.
    #[serde(default = "new_token")]
    pub action_token: String,
}

fn new_token() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

impl Default for ScheduledConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            enabled: false,
            profiles: Vec::new(),
            action_token: new_token(),
        }
    }
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("scheduled-cleanup.json")
}

impl ScheduledConfig {
    /// A file that exists but cannot be read is an error, never "no profiles": unattended runs
    /// and task repair must not act on a guess.
    pub fn load_from(path: &Path) -> Result<Self, String> {
        let raw = match fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("No se pudo leer la configuración: {e}")),
        };
        serde_json::from_str(&raw)
            .map_err(|e| format!("La configuración de limpieza programada no es válida: {e}"))
    }

    pub fn load() -> Result<Self, String> {
        Self::load_from(&config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        // Replace in one step: a crash mid-write must not leave a truncated file.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&config_path())
    }

    pub fn profile(&self, id: &str) -> Option<&CleanProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Adds or replaces a profile. Promotions are taken from the stored copy, never from the
    /// incoming one, so the editor cannot promote rules (one by one or in bulk).
    pub fn upsert_profile(
        &mut self,
        mut incoming: CleanProfile,
        catalog: &ScheduledCatalog,
    ) -> Result<(), String> {
        let stored = self.profile(&incoming.id).cloned();
        for r in &mut incoming.reglas {
            r.promovida_en = stored
                .as_ref()
                .and_then(|p| p.reglas.iter().find(|s| s.rule_id == r.rule_id))
                .and_then(|s| s.promovida_en.clone());
        }
        incoming.validate(catalog)?;
        let position = self.profiles.iter().position(|p| p.id == incoming.id);
        match position {
            Some(i) => self.profiles[i] = incoming,
            None if self.profiles.len() >= MAX_PROFILES => {
                return Err("Has alcanzado el máximo de perfiles.".to_string())
            }
            None => self.profiles.push(incoming),
        }
        Ok(())
    }

    pub fn remove_profile(&mut self, id: &str) -> Option<CleanProfile> {
        let idx = self.profiles.iter().position(|p| p.id == id)?;
        Some(self.profiles.remove(idx))
    }

    /// Promotes exactly one `revisar` rule of one profile to automatic.
    pub fn promote_rule(
        &mut self,
        profile_id: &str,
        rule_id: &str,
        confirmed: bool,
        catalog: &ScheduledCatalog,
    ) -> Result<(), String> {
        let rule = catalog
            .get(rule_id)
            .ok_or_else(|| format!("Regla desconocida: {rule_id}"))?;
        if rule.nivel != SafetyLevel::Revisar || !catalog.is_schedulable(rule) {
            return Err("Solo se pueden promover reglas de nivel revisar.".to_string());
        }
        if !confirmed {
            return Err("La promoción exige confirmación explícita.".to_string());
        }
        let entry = self
            .profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or("Perfil no encontrado.")?
            .reglas
            .iter_mut()
            .find(|r| r.rule_id == rule_id)
            .ok_or("Guarda el perfil con la regla antes de promoverla.")?;
        entry.promovida_en = Some(chrono::Utc::now().to_rfc3339());
        Ok(())
    }

    pub fn demote_rule(&mut self, profile_id: &str, rule_id: &str) -> Result<(), String> {
        let profile = self
            .profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or("Perfil no encontrado.")?;
        for r in profile.reglas.iter_mut().filter(|r| r.rule_id == rule_id) {
            r.promovida_en = None;
        }
        Ok(())
    }

    pub fn set_paused_all(&mut self, paused: bool) {
        for p in &mut self.profiles {
            p.pausado = paused;
        }
    }
}

/// Fails if the user's protection list exists but cannot be used. The interactive flows treat
/// that as an empty list; unattended deletion must not.
pub fn check_user_protection_file(path: &Path) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Entries {
        #[serde(rename = "entries", default)]
        _entries: Vec<crate::protection::ProtectedEntry>,
    }
    match fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("No se pudo leer la lista de rutas protegidas: {e}")),
        Ok(raw) => serde_json::from_str::<Entries>(&raw)
            .map(|_| ())
            .map_err(|e| format!("La lista de rutas protegidas no es válida: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> ScheduledCatalog {
        ScheduledCatalog::load().unwrap()
    }

    #[test]
    fn disabled_by_default_and_default_profile_is_safe_only() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = ScheduledConfig::load_from(&dir.path().join("none.json")).unwrap();
        assert!(!cfg.enabled && cfg.profiles.is_empty());

        let cat = catalog();
        let p = CleanProfile::default_weekly();
        p.validate(&cat).unwrap();
        assert!(p.condiciones.solo_con_corriente && p.condiciones.solo_inactivo);
        for r in &p.reglas {
            let rule = cat.get(&r.rule_id).unwrap();
            assert_eq!(rule.nivel, SafetyLevel::Seguro, "{}", r.rule_id);
            assert!(!rule.precondiciones.requires_admin, "{}", r.rule_id);
        }
    }

    #[test]
    fn unreadable_config_is_an_error_not_an_empty_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.json");
        fs::write(&path, "{ roto").unwrap();
        assert!(ScheduledConfig::load_from(&path).is_err());
    }

    #[test]
    fn profiles_saved_before_the_retries_load_with_the_defaults_and_do_not_change() {
        let old = r#"{"soloConCorriente":true,"detenerEnBateria":true,"soloInactivo":true,
            "inactivoMin":10,"detenerFinInactividad":true,"limiteMin":60,
            "espacioLibreMenorPct":null}"#;
        let loaded: Conditions = serde_json::from_str(old).unwrap();
        assert_eq!((loaded.reintento_min, loaded.reintentos_max), (30, 4));
        let written: serde_json::Value = serde_json::to_value(&loaded).unwrap();
        let before: serde_json::Value = serde_json::from_str(old).unwrap();
        assert_eq!(written, before);

        let changed = Conditions {
            reintento_min: 45,
            reintentos_max: 0,
            ..Conditions::default()
        };
        let text = serde_json::to_string(&changed).unwrap();
        assert_eq!(serde_json::from_str::<Conditions>(&text).unwrap(), changed);
    }

    #[test]
    fn retries_have_limits() {
        let valid = |reintento_min, reintentos_max| {
            Conditions {
                reintento_min,
                reintentos_max,
                ..Conditions::default()
            }
            .validate()
            .is_ok()
        };
        assert!(valid(5, 0) && valid(240, 4));
        assert!(!valid(4, 4) && !valid(241, 4) && !valid(30, 5));
    }

    #[test]
    fn config_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.json");
        let mut cfg = ScheduledConfig {
            enabled: true,
            ..ScheduledConfig::default()
        };
        cfg.upsert_profile(CleanProfile::default_weekly(), &catalog())
            .unwrap();
        cfg.save_to(&path).unwrap();
        assert_eq!(ScheduledConfig::load_from(&path).unwrap(), cfg);
    }

    #[test]
    fn the_editor_cannot_promote_and_promotion_is_one_confirmed_rule() {
        let cat = catalog();
        let mut cfg = ScheduledConfig::default();
        let mut p = CleanProfile::default_weekly();
        let mut smuggled = ProfileRule::new("proj-node-modules", Some(90 * 24));
        smuggled.promovida_en = Some("2026-01-01T00:00:00Z".to_string());
        p.reglas.push(smuggled);
        cfg.upsert_profile(p.clone(), &cat).unwrap();
        let promoted = |cfg: &ScheduledConfig| {
            cfg.profiles[0]
                .reglas
                .iter()
                .filter(|r| r.promovida_en.is_some())
                .map(|r| r.rule_id.clone())
                .collect::<Vec<_>>()
        };
        assert!(promoted(&cfg).is_empty());

        let id = DEFAULT_PROFILE_ID;
        assert!(cfg
            .promote_rule(id, "proj-node-modules", false, &cat)
            .is_err());
        assert!(cfg.promote_rule(id, "sys-user-temp", true, &cat).is_err());
        assert!(promoted(&cfg).is_empty());
        cfg.promote_rule(id, "proj-node-modules", true, &cat)
            .unwrap();
        assert_eq!(promoted(&cfg), ["proj-node-modules"]);
        // A later edit keeps the promotion; removing and re-adding the rule loses it.
        cfg.upsert_profile(p.clone(), &cat).unwrap();
        assert_eq!(promoted(&cfg), ["proj-node-modules"]);
        let mut without = p.clone();
        without.reglas.retain(|r| r.rule_id != "proj-node-modules");
        cfg.upsert_profile(without, &cat).unwrap();
        cfg.upsert_profile(p, &cat).unwrap();
        assert!(promoted(&cfg).is_empty());
    }

    #[test]
    fn rejects_unsafe_profiles() {
        let cat = catalog();
        let base = CleanProfile::default_weekly();
        let bad = |f: &dyn Fn(&mut CleanProfile)| {
            let mut p = base.clone();
            f(&mut p);
            assert!(p.validate(&cat).is_err(), "{p:?}");
        };
        bad(&|p| p.id = "a\" --x".to_string());
        bad(&|p| p.id = "../x".to_string());
        bad(&|p| p.reglas[0].antiguedad_min_horas = Some(1));
        bad(&|p| p.reglas.push(ProfileRule::new("no-existe", None)));
        bad(&|p| p.reglas.push(ProfileRule::new("sys-recycle-bin", None)));
        bad(&|p| p.unidades = vec!["C:\\Users".to_string()]);
        bad(&|p| p.condiciones.limite_min = 0);
        bad(&|p| {
            p.programacion = Schedule::Mensual {
                dia: 31,
                hora: 1,
                minuto: 0,
            }
        });
    }

    #[test]
    fn unusable_protection_list_is_detected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.json");
        assert!(check_user_protection_file(&path).is_ok());
        fs::write(&path, r#"{"entries":[]}"#).unwrap();
        assert!(check_user_protection_file(&path).is_ok());
        fs::write(&path, r#"{"entries":"#).unwrap();
        assert!(check_user_protection_file(&path).is_err());
    }
}
