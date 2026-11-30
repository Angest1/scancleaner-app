//! Guided accesses, settings cards, checklist steps and myths, each with its sources.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

use crate::dev_cleaner::schema::{Source, SourceKind, Verification};

const EMBEDDED: &str = include_str!("catalog.json");

/// Native programs the cards may open, always from System32.
pub const NATIVE_TOOLS: [&str; 2] = ["cleanmgr.exe", "OptionalFeatures.exe"];
/// Schemes of Windows the cards may open. `coreisolationreboot` restarts the computer: never.
const NATIVE_URIS: [&str; 2] = ["ms-settings:", "windowsdefender://coreisolation/"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionKind {
    Uri,
    Ejecutable,
    Web,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub tipo: ActionKind,
    pub destino: String,
    pub etiqueta: String,
}

impl Action {
    fn validate(&self, owner: &str) -> Result<(), String> {
        let ok = match self.tipo {
            ActionKind::Uri => {
                NATIVE_URIS.iter().any(|p| self.destino.starts_with(p))
                    && !self.destino.contains("reboot")
            }
            ActionKind::Ejecutable => NATIVE_TOOLS.contains(&self.destino.as_str()),
            ActionKind::Web => self.destino.starts_with("https://"),
        };
        if ok {
            Ok(())
        } else {
            Err(format!("{owner}: destino no permitido ({})", self.destino))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StateMethod {
    Ninguno,
    Frecuencia,
    Energia,
    IntegridadMemoria,
    Vmp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Access {
    pub id: String,
    pub titulo: String,
    pub que_hace: String,
    pub pasos: Vec<String>,
    #[serde(default)]
    pub ruta_medida: Option<String>,
    #[serde(default)]
    pub aviso_shaders: bool,
    #[serde(default)]
    pub requiere_steam: bool,
    #[serde(default)]
    pub accion: Option<Action>,
    pub enabled: bool,
    #[serde(default)]
    pub todo: Option<String>,
    pub fuentes: Vec<String>,
    pub verificado: Verification,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubItem {
    pub titulo: String,
    pub detalle: String,
    #[serde(default)]
    pub destacar_si_hibrida: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub grupo: String,
    pub titulo: String,
    pub que_hace: String,
    pub recomendacion: String,
    #[serde(default)]
    pub requisitos: Option<String>,
    #[serde(default)]
    pub riesgo: Option<String>,
    pub estado_metodo: StateMethod,
    #[serde(default)]
    pub subitems: Vec<SubItem>,
    /// Text the user has to accept before the page opens.
    #[serde(default)]
    pub confirmar: Option<String>,
    #[serde(default)]
    pub accion: Option<Action>,
    #[serde(default)]
    pub acciones: Vec<Action>,
    #[serde(default)]
    pub acciones_por_fabricante: BTreeMap<String, Vec<Action>>,
    pub enabled: bool,
    #[serde(default)]
    pub todo: Option<String>,
    pub fuentes: Vec<String>,
    pub verificado: Verification,
}

impl Card {
    pub fn all_actions(&self) -> impl Iterator<Item = &Action> {
        self.accion
            .iter()
            .chain(&self.acciones)
            .chain(self.acciones_por_fabricante.values().flatten())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub titulo: String,
    pub explicacion: String,
    /// Card whose action the step opens.
    #[serde(default)]
    pub ajuste: Option<String>,
    pub reinicio: bool,
    #[serde(default)]
    pub opcional: bool,
    /// Marked by the app when the state of its card reads as enabled.
    #[serde(default)]
    pub autodetecta: bool,
    pub enabled: bool,
    #[serde(default)]
    pub todo: Option<String>,
    pub fuentes: Vec<String>,
    pub verificado: Verification,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Myth {
    pub id: String,
    pub afirmacion: String,
    pub realidad: String,
    pub fuentes: Vec<String>,
    pub verificado: Verification,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamingCatalog {
    pub schema_version: u32,
    pub aviso_shaders: String,
    pub fuentes: BTreeMap<String, Source>,
    pub accesos: Vec<Access>,
    pub ajustes: Vec<Card>,
    pub checklist: Vec<Step>,
    pub mitos: Vec<Myth>,
    pub no_hace: Vec<String>,
}

/// At least one official source whose content could be read.
pub fn has_readable_official(sources: &[&Source]) -> bool {
    sources
        .iter()
        .any(|s| s.tipo == SourceKind::Oficial && !s.solo_indice)
}

/// Whether anything was tried on this family of Windows (10 or 11).
pub fn tried_on_family(verification: &Verification, running_build: u32) -> bool {
    let is_11 = |build: u32| build >= 22000;
    verification.builds.iter().any(|b| {
        b.split('.')
            .next()
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| is_11(n) == is_11(running_build))
    })
}

impl GamingCatalog {
    pub fn load() -> Result<Self, String> {
        let catalog: Self = serde_json::from_str(EMBEDDED)
            .map_err(|e| format!("Catálogo gaming no válido: {e}"))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn sources(&self, keys: &[String]) -> Vec<Source> {
        keys.iter()
            .filter_map(|k| self.fuentes.get(k).cloned())
            .collect()
    }

    pub fn validate(&self) -> Result<(), String> {
        for (key, source) in &self.fuentes {
            if !source.url.starts_with("https://") {
                return Err(format!("Fuente {key}: URL no válida."));
            }
        }
        for a in &self.accesos {
            self.check_item("acceso", &a.id, a.enabled, a.todo.as_deref(), &a.fuentes)?;
            if let Some(action) = &a.accion {
                action.validate(&a.id)?;
            }
        }
        for c in &self.ajustes {
            self.check_item("ajuste", &c.id, c.enabled, c.todo.as_deref(), &c.fuentes)?;
            for action in c.all_actions() {
                action.validate(&c.id)?;
            }
        }
        for s in &self.checklist {
            self.check_item("paso", &s.id, s.enabled, s.todo.as_deref(), &s.fuentes)?;
            if let Some(card) = &s.ajuste {
                if !self.ajustes.iter().any(|c| &c.id == card) {
                    return Err(format!("Paso {}: la tarjeta {card} no existe.", s.id));
                }
            }
        }
        for m in &self.mitos {
            self.check_item("mito", &m.id, true, None, &m.fuentes)?;
        }
        unique("acceso", self.accesos.iter().map(|a| &a.id))?;
        unique("ajuste", self.ajustes.iter().map(|c| &c.id))?;
        unique("paso", self.checklist.iter().map(|s| &s.id))
    }

    fn check_item(
        &self,
        kind: &str,
        id: &str,
        enabled: bool,
        todo: Option<&str>,
        keys: &[String],
    ) -> Result<(), String> {
        let mut sources = Vec::new();
        for key in keys {
            sources.push(
                self.fuentes
                    .get(key)
                    .ok_or_else(|| format!("{kind} {id}: fuente {key} desconocida."))?,
            );
        }
        check_sources(kind, id, enabled, todo, &sources)
    }

    /// Actions offered for an item, in the order the screen shows them.
    pub fn actions_of(&self, id: &str) -> Vec<Action> {
        if let Some(c) = self.ajustes.iter().find(|c| c.id == id && c.enabled) {
            return c.all_actions().cloned().collect();
        }
        self.accesos
            .iter()
            .filter(|a| a.id == id && a.enabled)
            .filter_map(|a| a.accion.clone())
            .collect()
    }

    pub fn verification_of(&self, id: &str) -> Option<&Verification> {
        self.ajustes
            .iter()
            .find(|c| c.id == id)
            .map(|c| &c.verificado)
            .or_else(|| {
                self.accesos
                    .iter()
                    .find(|a| a.id == id)
                    .map(|a| &a.verificado)
            })
    }
}

fn unique<'a>(kind: &str, ids: impl Iterator<Item = &'a String>) -> Result<(), String> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(format!("{kind} duplicado: {id}"));
        }
    }
    Ok(())
}

pub fn check_sources(
    kind: &str,
    id: &str,
    enabled: bool,
    todo: Option<&str>,
    sources: &[&Source],
) -> Result<(), String> {
    if enabled && !has_readable_official(sources) {
        return Err(format!("{kind} {id}: habilitado sin fuente oficial."));
    }
    if !enabled && !todo.is_some_and(|t| t.starts_with("TODO: verificar")) {
        return Err(format!("{kind} {id}: deshabilitado sin «TODO: verificar»."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> GamingCatalog {
        serde_json::from_str(EMBEDDED).unwrap()
    }

    #[test]
    fn the_embedded_catalog_is_valid() {
        GamingCatalog::load().unwrap();
    }

    #[test]
    fn an_enabled_item_without_an_official_source_is_rejected() {
        type Spoil = fn(&mut GamingCatalog);
        let cases: [(&str, Spoil); 4] = [
            ("acceso", |c| {
                c.accesos[0].fuentes = vec!["steam-uri".into()]
            }),
            ("ajuste", |c| c.ajustes[0].fuentes.clear()),
            ("paso", |c| c.checklist[0].fuentes = vec!["ghacks".into()]),
            ("mito", |c| c.mitos[0].fuentes.clear()),
        ];
        for (kind, spoil) in cases {
            let mut c = catalog();
            spoil(&mut c);
            let err = c.validate().unwrap_err();
            assert!(
                err.contains(kind) && err.contains("sin fuente oficial"),
                "{err}"
            );
        }
    }

    #[test]
    fn an_official_page_nobody_could_read_is_not_enough() {
        let mut c = catalog();
        c.ajustes[0].fuentes = vec!["soporte-gaming".into()];
        assert!(c.validate().is_err());
    }

    #[test]
    fn a_disabled_item_says_what_is_left_to_verify() {
        let mut c = catalog();
        let card = c.ajustes.iter_mut().find(|x| !x.enabled).unwrap();
        card.todo = None;
        assert!(c.validate().is_err());
    }

    #[test]
    fn actions_outside_the_native_list_are_rejected() {
        for (tipo, destino) in [
            (ActionKind::Uri, "steam://uninstall/10"),
            (ActionKind::Uri, "windowsdefender://coreisolationreboot/"),
            (ActionKind::Ejecutable, "reg.exe"),
            (ActionKind::Ejecutable, r"..\cleanmgr.exe"),
            (ActionKind::Web, "http://example.com"),
        ] {
            let mut c = catalog();
            c.ajustes[0].accion = Some(Action {
                tipo,
                destino: destino.into(),
                etiqueta: "x".into(),
            });
            assert!(c.validate().is_err(), "{destino}");
        }
    }

    #[test]
    fn disabled_items_offer_no_action() {
        assert!(catalog().actions_of("xbox-mode").is_empty());
        assert!(!catalog().actions_of("modo-juego").is_empty());
    }

    #[test]
    fn what_was_only_tried_on_windows_10_is_not_verified_on_11() {
        let v = Verification {
            fecha: "2026-11-30".into(),
            builds: vec!["19045.6466".into()],
        };
        assert!(tried_on_family(&v, 19045));
        assert!(!tried_on_family(&v, 26200));
        let none = Verification {
            builds: vec![],
            ..v
        };
        assert!(!tried_on_family(&none, 19045));
    }

    #[test]
    fn risky_cards_ask_before_opening() {
        for c in catalog().ajustes.iter().filter(|c| c.grupo == "avanzado") {
            assert!(c.confirmar.is_some() && c.riesgo.is_some(), "{}", c.id);
        }
    }
}
