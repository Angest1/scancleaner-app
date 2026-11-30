//! Settings cards with the state this computer reports.

use serde::Serialize;

use super::catalog::{tried_on_family, Action, Card, GamingCatalog, StateMethod};
use super::hardware::{Display, Gpu, PowerMode, SystemProbe};
use super::vmp::VmpConflicts;
use crate::dev_cleaner::schema::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StateValue {
    Activado,
    Desactivado,
    NoDisponible,
    Desconocido,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardState {
    pub valor: StateValue,
    pub detalle: String,
}

impl CardState {
    fn new(valor: StateValue, detalle: impl Into<String>) -> Self {
        Self {
            valor,
            detalle: detalle.into(),
        }
    }

    fn unknown() -> Self {
        Self::new(
            StateValue::Desconocido,
            "[[gaming.settings.checkInSettings]]",
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoticeLevel {
    Info,
    Aviso,
    Peligro,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub nivel: NoticeLevel,
    pub texto: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardView {
    #[serde(flatten)]
    pub card: Card,
    pub estado: CardState,
    pub avisos: Vec<Notice>,
    /// Position in `GamingCatalog::actions_of` of each action the card offers here.
    pub acciones_activas: Vec<OfferedAction>,
    pub fuentes_detalle: Vec<Source>,
    pub verificado_aqui: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferedAction {
    pub indice: usize,
    pub etiqueta: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsReport {
    pub windows_build: Option<u32>,
    pub gpus: Vec<Gpu>,
    pub pantallas: Vec<Display>,
    pub tiene_bateria: Option<bool>,
    pub tarjetas: Vec<CardView>,
}

/// What every card needs, read once.
pub struct Readings {
    pub build: Option<u32>,
    pub gpus: Result<Vec<Gpu>, String>,
    pub displays: Result<Vec<Display>, String>,
    pub battery: Option<bool>,
}

impl Readings {
    pub fn take(probe: &dyn SystemProbe) -> Self {
        Self {
            build: probe.windows_build(),
            gpus: probe.gpus(),
            displays: probe.displays(),
            battery: probe.has_battery(),
        }
    }
}

pub fn state_of(method: StateMethod, probe: &dyn SystemProbe, readings: &Readings) -> CardState {
    use StateValue::*;
    match method {
        StateMethod::Ninguno => CardState::unknown(),
        StateMethod::Frecuencia => match &readings.displays {
            Err(_) => CardState::unknown(),
            Ok(list) => {
                let text = list
                    .iter()
                    .map(|d| {
                        crate::msg!(
                            "gaming.settings.displayState",
                            name = d.nombre,
                            current = d.actual_hz,
                            maximum = d.maxima_hz
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                let below = list.iter().any(below_maximum);
                CardState::new(if below { Desactivado } else { Activado }, text)
            }
        },
        StateMethod::Energia => match probe.power_mode() {
            Ok(PowerMode::MaxPerformance) => {
                CardState::new(Activado, "[[gaming.settings.power.best]]")
            }
            Ok(PowerMode::HighPerformance) => {
                CardState::new(Desactivado, "[[gaming.settings.power.high]]")
            }
            Ok(PowerMode::Balanced) => {
                CardState::new(Desactivado, "[[gaming.settings.power.balanced]]")
            }
            Ok(PowerMode::BetterBattery) => {
                CardState::new(Desactivado, "[[gaming.settings.power.battery]]")
            }
            Ok(PowerMode::BatterySaver) => {
                CardState::new(Desactivado, "[[gaming.settings.power.saver]]")
            }
            // While a game runs Windows reports its own mode, not the chosen one.
            Ok(PowerMode::GameMode | PowerMode::Other) | Err(_) => CardState::unknown(),
        },
        StateMethod::IntegridadMemoria => match probe.memory_integrity() {
            Ok(true) => CardState::new(Activado, "[[gaming.settings.running]]"),
            Ok(false) => CardState::new(Desactivado, "[[gaming.settings.notRunning]]"),
            Err(_) => CardState::unknown(),
        },
        StateMethod::Vmp => match probe.vmp_state() {
            Ok(1) => CardState::new(Activado, "[[gaming.settings.installed]]"),
            Ok(2) => CardState::new(Desactivado, "[[gaming.settings.notInstalled]]"),
            Ok(3) => CardState::new(NoDisponible, "[[gaming.settings.notAvailable]]"),
            Ok(_) | Err(_) => CardState::unknown(),
        },
    }
}

/// 59 and 60 Hz are the same mode with different rounding.
fn below_maximum(d: &Display) -> bool {
    d.actual_hz + 1 < d.maxima_hz
}

fn notices(card: &Card, readings: &Readings, conflicts: &VmpConflicts) -> Vec<Notice> {
    let mut out = Vec::new();
    let mut add = |nivel, texto: String| out.push(Notice { nivel, texto });
    match card.id.as_str() {
        "pantalla" => {
            for d in readings
                .displays
                .iter()
                .flatten()
                .filter(|d| below_maximum(d))
            {
                add(
                    NoticeLevel::Aviso,
                    crate::msg!(
                        "gaming.settings.belowMaximum",
                        name = d.nombre,
                        current = d.actual_hz,
                        maximum = d.maxima_hz
                    ),
                );
            }
        }
        "graficos" => {
            if hybrid(readings) {
                add(NoticeLevel::Info, "[[gaming.settings.hybridGpu]]".into());
            }
        }
        "modo-energia" => {
            if readings.battery == Some(true) {
                add(NoticeLevel::Aviso, "[[gaming.settings.laptop]]".into());
            }
        }
        "driver-gpu" => match &readings.gpus {
            Ok(list) => {
                for gpu in list {
                    add(NoticeLevel::Info, gpu.nombre.clone());
                }
            }
            Err(_) => add(NoticeLevel::Info, "[[gaming.settings.gpuUnknown]]".into()),
        },
        "integridad-memoria" => add(
            NoticeLevel::Peligro,
            "[[gaming.settings.memoryIntegrityRisk]]".into(),
        ),
        "vmp" => {
            if !conflicts.detectados.is_empty() {
                add(
                    NoticeLevel::Peligro,
                    crate::msg!(
                        "gaming.settings.willBreak",
                        items = conflicts.detectados.join(", ")
                    ),
                );
            }
            if !conflicts.sin_comprobar.is_empty() {
                add(
                    NoticeLevel::Aviso,
                    crate::msg!(
                        "gaming.settings.unchecked",
                        items = conflicts.sin_comprobar.join(", ")
                    ),
                );
            }
            if conflicts.detectados.is_empty() {
                add(
                    NoticeLevel::Aviso,
                    "[[gaming.settings.otherVirtualization]]".into(),
                );
            }
        }
        _ => {}
    }
    out
}

fn hybrid(readings: &Readings) -> bool {
    readings.gpus.as_ref().is_ok_and(|g| g.len() > 1)
}

/// Opens only what was tried on this family of Windows; vendor pages only for detected vendors.
fn offered(
    catalog: &GamingCatalog,
    card: &Card,
    readings: &Readings,
    verified: bool,
) -> Vec<OfferedAction> {
    if !verified {
        return Vec::new();
    }
    let vendors: Vec<&str> = match &readings.gpus {
        Ok(list) => list.iter().map(|g| g.fabricante.as_str()).collect(),
        Err(_) => card
            .acciones_por_fabricante
            .keys()
            .map(String::as_str)
            .collect(),
    };
    let applies = |action: &Action| {
        let vendor = card
            .acciones_por_fabricante
            .iter()
            .find(|(_, list)| list.contains(action));
        vendor.is_none_or(|(name, _)| vendors.contains(&name.as_str()))
    };
    catalog
        .actions_of(&card.id)
        .into_iter()
        .enumerate()
        .filter(|(_, a)| applies(a))
        .map(|(indice, a)| OfferedAction {
            indice,
            etiqueta: a.etiqueta,
        })
        .collect()
}

pub fn report(
    catalog: &GamingCatalog,
    probe: &dyn SystemProbe,
    conflicts: &VmpConflicts,
) -> SettingsReport {
    let readings = Readings::take(probe);
    let hybrid = hybrid(&readings);
    let tarjetas = catalog
        .ajustes
        .iter()
        .filter(|c| c.enabled)
        .map(|c| {
            let mut card = c.clone();
            // The highlight only makes sense on a computer with several adapters.
            for item in &mut card.subitems {
                item.destacar_si_hibrida &= hybrid;
            }
            let verificado_aqui = readings
                .build
                .is_some_and(|b| tried_on_family(&c.verificado, b));
            CardView {
                estado: state_of(c.estado_metodo, probe, &readings),
                avisos: notices(c, &readings, conflicts),
                acciones_activas: offered(catalog, c, &readings, verificado_aqui),
                fuentes_detalle: catalog.sources(&c.fuentes),
                verificado_aqui,
                card,
            }
        })
        .collect();
    SettingsReport {
        windows_build: readings.build,
        gpus: readings.gpus.unwrap_or_default(),
        pantallas: readings.displays.unwrap_or_default(),
        tiene_bateria: readings.battery,
        tarjetas,
    }
}

#[cfg(test)]
mod tests {
    use super::super::hardware::tests::FakeProbe;
    use super::*;

    fn gpu(fabricante: &str) -> Gpu {
        Gpu {
            nombre: format!("GPU {fabricante}"),
            fabricante: fabricante.into(),
        }
    }

    fn run(probe: &FakeProbe, conflicts: &VmpConflicts) -> SettingsReport {
        report(&GamingCatalog::load().unwrap(), probe, conflicts)
    }

    fn card<'a>(r: &'a SettingsReport, id: &str) -> &'a CardView {
        r.tarjetas.iter().find(|c| c.card.id == id).unwrap()
    }

    #[test]
    fn a_read_that_fails_is_unknown_on_every_card() {
        let r = run(&FakeProbe::default(), &VmpConflicts::default());
        assert!(!r.tarjetas.is_empty());
        for c in &r.tarjetas {
            assert_eq!(c.estado, CardState::unknown(), "{}", c.card.id);
        }
    }

    #[test]
    fn states_follow_the_documented_values() {
        let probe = FakeProbe {
            power: Ok(PowerMode::MaxPerformance),
            integrity: Ok(true),
            vmp: Ok(2),
            displays: Ok(vec![Display {
                nombre: "Pantalla 1".into(),
                actual_hz: 60,
                maxima_hz: 144,
            }]),
            ..Default::default()
        };
        let r = run(&probe, &VmpConflicts::default());
        assert_eq!(card(&r, "modo-energia").estado.valor, StateValue::Activado);
        assert_eq!(
            card(&r, "integridad-memoria").estado.valor,
            StateValue::Activado
        );
        assert_eq!(card(&r, "vmp").estado.valor, StateValue::Desactivado);
        assert_eq!(card(&r, "pantalla").estado.valor, StateValue::Desactivado);
        let notice = crate::i18n::resolve_in("es", &card(&r, "pantalla").avisos[0].texto);
        assert!(notice.contains("144 Hz"));
        assert_eq!(card(&r, "modo-juego").estado.valor, StateValue::Desconocido);
    }

    #[test]
    fn rounding_of_the_refresh_rate_is_not_a_warning() {
        let probe = FakeProbe {
            displays: Ok(vec![Display {
                nombre: "Pantalla 1".into(),
                actual_hz: 59,
                maxima_hz: 60,
            }]),
            ..Default::default()
        };
        let r = run(&probe, &VmpConflicts::default());
        assert_eq!(card(&r, "pantalla").estado.valor, StateValue::Activado);
        assert!(card(&r, "pantalla").avisos.is_empty());
    }

    #[test]
    fn the_power_mode_of_a_running_game_is_not_the_chosen_one() {
        let probe = FakeProbe {
            power: Ok(PowerMode::GameMode),
            ..Default::default()
        };
        let r = run(&probe, &VmpConflicts::default());
        assert_eq!(
            card(&r, "modo-energia").estado.valor,
            StateValue::Desconocido
        );
    }

    #[test]
    fn vmp_conflicts_are_listed_in_red() {
        let conflicts = VmpConflicts {
            detectados: vec!["WSL2 (Ubuntu)".into(), "Docker Desktop".into()],
            sin_comprobar: vec![],
        };
        let r = run(&FakeProbe::default(), &conflicts);
        let avisos = &card(&r, "vmp").avisos;
        assert_eq!(avisos.len(), 1);
        assert_eq!(avisos[0].nivel, NoticeLevel::Peligro);
        assert_eq!(
            crate::i18n::resolve_in("es", &avisos[0].texto),
            "Desactivarla romperá: WSL2 (Ubuntu), Docker Desktop"
        );
    }

    #[test]
    fn the_driver_card_offers_only_the_detected_vendors() {
        let labels = |gpus| {
            let probe = FakeProbe {
                gpus,
                ..Default::default()
            };
            card(&run(&probe, &VmpConflicts::default()), "driver-gpu")
                .acciones_activas
                .iter()
                .map(|a| crate::i18n::resolve_in("es", &a.etiqueta))
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(Ok(vec![gpu("amd")])), ["Drivers de AMD"]);
        assert_eq!(
            labels(Ok(vec![gpu("intel"), gpu("nvidia")])),
            ["Asistente de Intel", "Drivers de NVIDIA", "NVIDIA App"]
        );
        assert!(labels(Ok(vec![gpu("otro")])).is_empty());
        assert_eq!(labels(Err("x".into())).len(), 4);
    }

    #[test]
    fn the_per_app_gpu_is_highlighted_only_with_several_adapters() {
        let highlighted = |gpus| {
            let probe = FakeProbe {
                gpus: Ok(gpus),
                ..Default::default()
            };
            let r = run(&probe, &VmpConflicts::default());
            let g = card(&r, "graficos");
            (
                g.card.subitems.iter().any(|s| s.destacar_si_hibrida),
                !g.avisos.is_empty(),
            )
        };
        assert_eq!(highlighted(vec![gpu("amd")]), (false, false));
        assert_eq!(highlighted(vec![gpu("intel"), gpu("nvidia")]), (true, true));
    }

    #[test]
    fn a_laptop_gets_the_power_warning() {
        let warned = |battery| {
            let probe = FakeProbe {
                battery,
                ..Default::default()
            };
            !card(&run(&probe, &VmpConflicts::default()), "modo-energia")
                .avisos
                .is_empty()
        };
        assert!(warned(Some(true)));
        assert!(!warned(Some(false)));
    }

    #[test]
    fn nothing_is_opened_on_a_windows_it_was_not_tried_on() {
        let on = |build| {
            run(
                &FakeProbe {
                    build,
                    ..Default::default()
                },
                &VmpConflicts::default(),
            )
        };
        let offers = |r: &SettingsReport| r.tarjetas.iter().any(|c| !c.acciones_activas.is_empty());
        assert!(offers(&on(Some(19045))));
        assert!(!offers(&on(Some(26200))));
        assert!(!offers(&on(None)));
    }

    #[test]
    fn xbox_mode_stays_hidden() {
        let r = run(&FakeProbe::default(), &VmpConflicts::default());
        assert!(!r.tarjetas.iter().any(|c| c.card.id == "xbox-mode"));
    }
}
