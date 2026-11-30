//! Toasts of the background mode. Windows itself applies Do Not Disturb / Focus Assist.

use windows::core::HSTRING;
use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};

use crate::diagnostics;
use crate::scheduled::activation::{self, AUMID};
use crate::scheduled::toast::{escape, show as show_xml};
use crate::startup::{OPEN_URI_PREFIX, QUICK_CLEAN_URI_PREFIX};

use super::alerts::Recoverable;
use super::tray_model::TrayDrive;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub title: String,
    pub lines: Vec<String>,
    /// What a click on the toast does.
    pub launch: String,
    pub actions: Vec<(&'static str, String)>,
}

fn page(name: &str) -> String {
    format!("{OPEN_URI_PREFIX}{name}")
}

fn quick_clean(token: &str) -> String {
    format!("{QUICK_CLEAN_URI_PREFIX}{token}")
}

pub fn first_hint() -> Toast {
    Toast {
        title: "[[toast.background.title]]".to_string(),
        lines: vec![
            "[[toast.background.body]]".to_string(),
            "[[toast.background.hidden]]".to_string(),
        ],
        launch: page("home"),
        actions: Vec::new(),
    }
}

pub fn low_space(drive: &TrayDrive, found: Recoverable, token: &str) -> Toast {
    let letter = drive.root.trim_end_matches('\\');
    let mut lines = vec![crate::msg!(
        "toast.lowSpace.free",
        free = crate::i18n::bytes(drive.free),
        total = crate::i18n::bytes(drive.total)
    )];
    if found.safe > 0 || found.review > 0 {
        lines.push(crate::msg!(
            "toast.lowSpace.recoverable",
            safe = crate::i18n::bytes(found.safe),
            review = crate::i18n::bytes(found.review)
        ));
    }
    Toast {
        title: crate::msg!("toast.lowSpace.title", letter = letter),
        lines,
        launch: page("dev_cleaner"),
        actions: vec![
            ("[[quickClean.title]]", quick_clean(token)),
            ("[[toast.viewDetail]]", page("dev_cleaner")),
        ],
    }
}

pub fn confirm_quick_clean(bytes: u64, token: &str) -> Toast {
    Toast {
        title: crate::msg!("toast.quickClean.title", size = crate::i18n::bytes(bytes)),
        lines: vec!["[[toast.quickClean.body]]".to_string()],
        launch: page("dev_cleaner"),
        actions: vec![
            ("[[toast.quickClean.action]]", quick_clean(token)),
            ("[[toast.viewDetail]]", page("dev_cleaner")),
        ],
    }
}

pub fn notice(title: &str, line: &str) -> Toast {
    Toast {
        title: title.to_string(),
        lines: vec![line.to_string()],
        launch: page("home"),
        actions: Vec::new(),
    }
}

pub fn xml(t: &Toast) -> String {
    let texts: String = std::iter::once(&t.title)
        .chain(&t.lines)
        .map(|l| format!("<text>{}</text>", escape(l)))
        .collect();
    let actions: String = t
        .actions
        .iter()
        .map(|(label, uri)| {
            format!(
                "<action content=\"{}\" activationType=\"protocol\" arguments=\"{}\"/>",
                escape(label),
                escape(uri)
            )
        })
        .collect();
    format!(
        "<toast activationType=\"protocol\" launch=\"{}\">\
         <visual><binding template=\"ToastGeneric\">{texts}</binding></visual>\
         <actions>{actions}</actions></toast>",
        escape(&t.launch)
    )
}

fn enabled() -> windows::core::Result<bool> {
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?;
    Ok(notifier.Setting()? == NotificationSetting::Enabled)
}

/// False if the user will not see it.
pub fn show(t: &Toast) -> bool {
    // Turning scheduled cleanups off removes the registration.
    if let Err(e) = activation::register() {
        diagnostics::log_warn(&e);
        return false;
    }
    if let Err(e) = show_xml(&xml(t)) {
        diagnostics::log_warn(&format!("Could not show the notification: {e}"));
        return false;
    }
    // Windows only knows the app, and its notification settings, after the first toast.
    enabled().unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup::{parse_startup_args, StartupMode};

    const TOKEN: &str = "3f2504e04f8941d39a0c0305e82c3301";
    const GIB: u64 = 1024 * 1024 * 1024;

    fn drive() -> TrayDrive {
        TrayDrive {
            root: r"C:\".to_string(),
            total: 500 * GIB,
            free: 9 * GIB,
            low: true,
        }
    }

    #[test]
    fn every_link_is_one_the_app_understands() {
        let found = Recoverable {
            safe: GIB,
            review: 2 * GIB,
        };
        for t in [
            first_hint(),
            low_space(&drive(), found, TOKEN),
            confirm_quick_clean(GIB, TOKEN),
            notice("a", "b"),
        ] {
            for uri in std::iter::once(&t.launch).chain(t.actions.iter().map(|(_, u)| u)) {
                let mode = parse_startup_args(std::slice::from_ref(uri));
                assert!(
                    matches!(
                        mode,
                        StartupMode::OpenPage { .. } | StartupMode::QuickClean { .. }
                    ),
                    "{uri}"
                );
            }
        }
    }

    #[test]
    fn low_space_says_what_is_free_and_what_can_be_recovered() {
        let found = Recoverable {
            safe: 3 * GIB,
            review: 12 * GIB,
        };
        let t = low_space(&drive(), found, TOKEN);
        let es = |m: &str| crate::i18n::resolve_in("es", m);
        assert_eq!(es(&t.title), "Poco espacio en C:");
        let lines: Vec<_> = t.lines.iter().map(|l| es(l)).collect();
        assert_eq!(
            lines,
            [
                "Quedan 9,0 GB libres de 500 GB.",
                "Se pueden recuperar 3,0 GB seguros y 12,0 GB por revisar."
            ]
        );
        let labels: Vec<_> = t.actions.iter().map(|a| es(a.0)).collect();
        assert_eq!(labels, ["Limpieza rápida", "Ver detalle"]);
        // Without an index it does not invent figures.
        assert_eq!(
            low_space(&drive(), Recoverable::default(), TOKEN)
                .lines
                .len(),
            1
        );
    }

    #[test]
    fn the_xml_has_the_text_in_the_language_of_the_app() {
        let out = xml(&confirm_quick_clean(3 * GIB, TOKEN));
        assert!(out.contains("<text>Quick clean: 3.0 GB</text>"), "{out}");
        assert!(out.contains("content=\"Clean now\"") && !out.contains("[["));
    }

    #[test]
    fn the_xml_is_escaped() {
        let out = xml(&notice("a<b", "c & \"d\""));
        assert!(out.contains("a&lt;b") && out.contains("c &amp; &quot;d&quot;"));
    }
}
