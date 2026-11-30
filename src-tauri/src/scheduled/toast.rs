//! Windows toasts at the end of a run. Windows itself applies Do Not Disturb / Focus Assist.

use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

use crate::gaming::activity::{self, WinActivity};
use crate::i18n;

use super::activation::{self, AUMID};
use super::profile::{NotifyPolicy, ScheduledConfig};
use super::runner::{should_notify, RunOutcome, RunSummary};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastContent {
    pub title: String,
    pub lines: Vec<String>,
    pub run_id: String,
}

/// The only rule category that is not a product name.
fn category_label(category: &str) -> &str {
    match category {
        "Sistema" => "[[categories.rule.sistema]]",
        other => other,
    }
}

/// Messages of the toast, or `None` if the profile asks for silence.
pub fn build_toast(policy: &NotifyPolicy, s: &RunSummary) -> Option<ToastContent> {
    if !should_notify(policy, s) {
        return None;
    }
    let freed = i18n::bytes(s.real_freed_bytes);
    let title = match s.outcome {
        RunOutcome::Exito | RunOutcome::Omitida | RunOutcome::Pospuesta => {
            crate::msg!("toast.run.freed", freed = freed)
        }
        RunOutcome::Parcial => crate::msg!("toast.run.partial", freed = freed),
        RunOutcome::Error | RunOutcome::Interrumpida
            if s.profile_id == crate::background::quick_clean::PROFILE_ID =>
        {
            "[[toast.run.quickFailed]]".to_string()
        }
        RunOutcome::Error | RunOutcome::Interrumpida => "[[toast.run.scheduledFailed]]".to_string(),
    };
    let mut lines = Vec::new();
    if let Some(reason) = &s.reason {
        lines.push(reason.clone());
    }
    let summary: Vec<String> = s
        .categories
        .iter()
        .map(|c| {
            let category = category_label(&c.categoria);
            crate::msg!(
                "toast.run.category",
                category = category,
                size = i18n::bytes(c.bytes)
            )
        })
        .collect();
    if !summary.is_empty() {
        lines.push(summary.join(" · "));
    }
    if s.review_bytes > 0 {
        lines.push(crate::msg!(
            "toast.run.review",
            size = crate::i18n::bytes(s.review_bytes)
        ));
    }
    // A toast shows the title and two more lines.
    if lines.len() > 2 {
        let tail = lines.split_off(1).join(" · ");
        lines.push(tail);
    }
    Some(ToastContent {
        title,
        lines,
        run_id: s.run_id.clone(),
    })
}

/// Translates and escapes.
pub(crate) fn escape(text: &str) -> String {
    i18n::resolve(text)
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&apos;".to_string(),
            c => c.to_string(),
        })
        .collect()
}

pub fn toast_xml(t: &ToastContent, pause_token: &str) -> String {
    let open = escape(&activation::run_uri(&t.run_id));
    let pause = escape(&activation::pause_uri(pause_token));
    let view = escape("[[toast.viewDetail]]");
    let stop = escape("[[toast.run.pause]]");
    let texts: String = std::iter::once(&t.title)
        .chain(&t.lines)
        .map(|l| format!("<text>{}</text>", escape(l)))
        .collect();
    format!(
        "<toast activationType=\"protocol\" launch=\"{open}\">\
         <visual><binding template=\"ToastGeneric\">{texts}</binding></visual>\
         <actions>\
         <action content=\"{view}\" activationType=\"protocol\" arguments=\"{open}\"/>\
         <action content=\"{stop}\" activationType=\"protocol\" \
         arguments=\"{pause}\"/>\
         </actions></toast>"
    )
}

// TODO: verificar en Windows 11 que basta el AUMID registrado en HKCU, sin acceso directo en el
// menú Inicio.
pub(crate) fn show(xml: &str) -> windows::core::Result<()> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&toast)
}

/// During a game only a failed run interrupts; the history keeps the rest.
fn silenced(outcome: RunOutcome, in_game: bool) -> bool {
    in_game && !matches!(outcome, RunOutcome::Error | RunOutcome::Interrumpida)
}

pub fn notify_run(policy: &NotifyPolicy, s: &RunSummary) {
    if silenced(s.outcome, activity::current(&WinActivity).en_juego) {
        return;
    }
    let Some(content) = build_toast(policy, s) else {
        return;
    };
    let token = ScheduledConfig::load()
        .map(|c| c.action_token)
        .unwrap_or_default();
    let _ = show(&toast_xml(&content, &token));
}

/// The toast subsystem keeps working briefly after `Show`; a process that exits at once may
/// lose the notification.
pub fn flush() {
    std::thread::sleep(std::time::Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduled::profile::CleanProfile;
    use crate::scheduled::rules::RunMode;
    use crate::scheduled::runner::CategoryFreed;

    const MB: u64 = 1024 * 1024;

    fn summary(outcome: RunOutcome, real_mb: u64) -> RunSummary {
        let mut s = RunSummary::new(&CleanProfile::default_weekly(), RunMode::User, "r1");
        s.outcome = outcome;
        s.real_freed_bytes = real_mb * MB;
        s
    }

    #[test]
    fn follows_the_profile_but_errors_always_notify() {
        let policies = [
            (NotifyPolicy::Siempre, true),
            (NotifyPolicy::SiLiberaMas { mb: 100 }, false),
            (NotifyPolicy::Nunca, false),
        ];
        for (policy, expected) in policies {
            assert_eq!(
                build_toast(&policy, &summary(RunOutcome::Exito, 50)).is_some(),
                expected,
                "{policy:?}"
            );
            for bad in [RunOutcome::Error, RunOutcome::Parcial] {
                let mut s = summary(bad, 0);
                s.reason = Some("motivo".to_string());
                let t = build_toast(&policy, &s).expect("los errores siempre notifican");
                assert_eq!(t.lines[0], "motivo");
            }
            for quiet in [RunOutcome::Omitida, RunOutcome::Pospuesta] {
                assert!(build_toast(&policy, &summary(quiet, 0)).is_none());
            }
        }
        let more = NotifyPolicy::SiLiberaMas { mb: 100 };
        assert!(build_toast(&more, &summary(RunOutcome::Exito, 101)).is_some());
    }

    #[test]
    fn during_a_game_only_failures_interrupt() {
        for (outcome, quiet) in [
            (RunOutcome::Exito, true),
            (RunOutcome::Parcial, true),
            (RunOutcome::Omitida, true),
            (RunOutcome::Pospuesta, true),
            (RunOutcome::Error, false),
            (RunOutcome::Interrumpida, false),
        ] {
            assert_eq!(silenced(outcome, true), quiet, "{outcome:?}");
            assert!(!silenced(outcome, false), "{outcome:?}");
        }
    }

    #[test]
    fn shows_freed_space_categories_and_review_bytes_escaped() {
        let mut s = summary(RunOutcome::Exito, 1536);
        s.categories = vec![CategoryFreed {
            categoria: "Sistema<".to_string(),
            bytes: 10 * MB,
        }];
        s.review_bytes = 2048 * MB;
        let t = build_toast(&NotifyPolicy::Siempre, &s).unwrap();
        let es = |m: &str| i18n::resolve_in("es", m);
        assert_eq!(es(&t.title), "Liberados 1,5 GB");
        let lines: Vec<_> = t.lines.iter().map(|l| es(l)).collect();
        assert_eq!(lines, ["Sistema<: 10,0 MB", "2,0 GB para revisar"]);
        // The process speaks English until it reads the settings.
        let xml = toast_xml(&t, "tok");
        assert!(xml.contains("Sistema&lt;: 10.0 MB"));
        assert!(xml.contains("View details") && xml.contains("Pause scheduled cleanups"));
        assert!(!xml.contains("[["));
    }
}
