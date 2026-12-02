use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::i18n;
use crate::search::saved::{self, SavedSearch};
use crate::startup::normalize_drive_arg;
use crate::storage::app_data_dir;

/// What the X button (and Alt+F4) does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseAction {
    #[default]
    Ask,
    Tray,
    Exit,
}

/// Low free space: below `percent` of the drive or below `gb`, whichever is larger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceThreshold {
    pub enabled: bool,
    pub percent: u8,
    pub gb: u32,
}

impl Default for SpaceThreshold {
    fn default() -> Self {
        Self {
            enabled: true,
            percent: 10,
            gb: 20,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LowSpaceSettings {
    #[serde(default)]
    pub general: SpaceThreshold,
    /// Overrides by drive root (`C:\`).
    #[serde(default)]
    pub drives: BTreeMap<String, SpaceThreshold>,
}

impl LowSpaceSettings {
    pub fn for_drive(&self, root: &str) -> SpaceThreshold {
        match self.drives.get(root) {
            Some(own) => SpaceThreshold {
                enabled: own.enabled && self.general.enabled,
                ..*own
            },
            None => self.general,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        for t in std::iter::once(&self.general).chain(self.drives.values()) {
            if !(1..=90).contains(&t.percent) || t.gb > 100_000 {
                return Err("[[errors.settings.lowSpace]]".to_string());
            }
        }
        for root in self.drives.keys() {
            if normalize_drive_arg(root).as_ref() != Some(root) {
                return Err(crate::msg!("errors.invalidDrive", drive = root));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// Omitir la secuencia animada de la pantalla de carga al iniciar.
    #[serde(default)]
    pub skip_startup_animation: bool,
    /// Incluir Alternate Data Streams (ADS) en el cálculo de espacio NTFS.
    #[serde(default)]
    pub include_ads: bool,
    /// Iniciar con Windows minimizado en la bandeja del sistema (off por defecto).
    #[serde(default)]
    pub start_with_windows_tray: bool,
    /// Timeout en minutos para vigilar desinstaladores nativos de Windows (default 10).
    #[serde(default = "default_uninstall_timeout_mins")]
    pub uninstall_watch_timeout_mins: u64,
    /// Porcentaje de deriva de espacio libre que dispara reconciliación (default 1.0%).
    #[serde(default = "default_drift_percent")]
    pub drift_threshold_percent: f64,
    /// Umbral mínimo absoluto en GB para deriva de espacio libre (default 1 GB).
    #[serde(default = "default_drift_gb")]
    pub drift_threshold_gb: u64,
    /// Al cerrar la ventana: preguntar, minimizar a la bandeja o salir.
    #[serde(default)]
    pub close_action: CloseAction,
    /// El botón minimizar lleva la app a la bandeja.
    #[serde(default)]
    pub minimize_to_tray: bool,
    /// En la bandeja, seguir los cambios del disco. Si no, se sincroniza al abrir.
    #[serde(default = "default_true")]
    pub keep_index_in_background: bool,
    #[serde(default)]
    pub low_space: LowSpaceSettings,
    /// `system` or the code of a language of `locales/`.
    #[serde(default = "default_language")]
    pub language: String,
    /// Searches the user keeps. Only the search commands change them.
    #[serde(default, deserialize_with = "saved::lenient_list")]
    pub saved_searches: Vec<SavedSearch>,
    /// What the disk-usage history records and for how long.
    #[serde(default)]
    pub history: crate::history::HistorySettings,
    /// Explorer context menu. `None` until the installer or the user decides.
    #[serde(default)]
    pub explorer_menu: Option<bool>,
}

fn default_language() -> String {
    i18n::SYSTEM.to_string()
}
fn default_true() -> bool {
    true
}
fn default_uninstall_timeout_mins() -> u64 {
    10
}
fn default_drift_percent() -> f64 {
    1.0
}
fn default_drift_gb() -> u64 {
    1
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            skip_startup_animation: false,
            include_ads: false,
            start_with_windows_tray: false,
            uninstall_watch_timeout_mins: default_uninstall_timeout_mins(),
            drift_threshold_percent: default_drift_percent(),
            drift_threshold_gb: default_drift_gb(),
            close_action: CloseAction::default(),
            minimize_to_tray: false,
            keep_index_in_background: true,
            low_space: LowSpaceSettings::default(),
            language: default_language(),
            saved_searches: Vec::new(),
            history: Default::default(),
            explorer_menu: None,
        }
    }
}

pub fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

impl AppSettings {
    pub fn load_from(path: &Path) -> Self {
        if !path.exists() {
            return Self::default();
        }
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default()
    }

    pub fn load() -> Self {
        Self::load_from(&settings_path())
    }

    /// A language the app does not have becomes `system`.
    pub fn check_language(&mut self) {
        if !i18n::codes().contains(&self.language.as_str()) {
            self.language = default_language();
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&settings_path())
    }

    /// Writes the settings to `path` with the saved searches the file already has: only the
    /// commands of the saved searches change them, never a save of the whole settings.
    pub fn save_keeping_searches_to(&mut self, path: &Path) -> Result<(), String> {
        self.saved_searches = Self::load_from(path).saved_searches;
        self.save_to(path)
    }
}
