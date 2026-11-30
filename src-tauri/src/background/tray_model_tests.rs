use super::*;

const GIB: u64 = 1024 * 1024 * 1024;

fn drive(root: &str, free_gb: u64, total_gb: u64, low: bool) -> TrayDrive {
    TrayDrive {
        root: root.to_string(),
        total: total_gb * GIB,
        free: free_gb * GIB,
        low,
    }
}

fn snapshot() -> Snapshot {
    Snapshot {
        lang: "es",
        drives: vec![
            drive(r"C:\", 120, 1024, false),
            drive(r"D:\", 500, 1024, false),
        ],
        system_root: r"C:\".to_string(),
        ..Snapshot::default()
    }
}

fn find(s: &Snapshot, id: &str) -> Option<(String, bool)> {
    s.menu().into_iter().find_map(|e| match e {
        Entry::Item {
            id: i,
            text,
            enabled,
        } if i == id => Some((text, enabled)),
        _ => None,
    })
}

#[test]
fn the_tooltip_has_the_system_drive_and_the_state_only_when_there_is_one() {
    let mut s = snapshot();
    assert_eq!(s.tooltip(), "ScanCleaner\nC: 120 GB libres de 1,0 TB");
    s.work = Work::Cleaning(Some(40));
    assert!(s.tooltip().ends_with("\nLimpieza en curso: 40 %"));
    s.work = Work::Idle;
    s.drives[1].low = true;
    s.last_run_failed = true;
    assert!(s
        .tooltip()
        .ends_with("\nPoco espacio: D:\nLa última limpieza falló"));
}

#[test]
fn the_tooltip_never_exceeds_the_shell_limit() {
    let mut s = snapshot();
    s.drives
        .extend((b'E'..=b'Z').map(|l| drive(&format!("{}:\\", l as char), 1, 100, true)));
    s.work = Work::Syncing;
    s.last_run_failed = true;
    let tip = s.tooltip();
    assert_eq!(tip.encode_utf16().count(), TOOLTIP_UNITS);
    assert!(tip.ends_with('…'));
}

#[test]
fn the_icon_shows_work_first_and_then_alerts() {
    let mut s = snapshot();
    assert_eq!(s.icon(), IconKind::Normal);
    s.last_run_failed = true;
    assert_eq!(s.icon(), IconKind::Alert);
    s.work = Work::Syncing;
    assert_eq!(s.icon(), IconKind::Working);
    s.work = Work::Cleaning(None);
    assert_eq!(s.icon(), IconKind::Working);
    s.work = Work::Idle;
    s.last_run_failed = false;
    s.drives[0].low = true;
    assert_eq!(s.icon(), IconKind::Alert);
}

#[test]
fn the_menu_follows_the_agreed_order() {
    let mut s = snapshot();
    s.review_bytes = 3 * GIB;
    s.schedule = Schedule::On(Some("01/12/2026 13:00".to_string()));
    let shape: Vec<String> = s
        .menu()
        .into_iter()
        .map(|e| match e {
            Entry::Separator => "-".to_string(),
            Entry::Item { id, .. } => id,
        })
        .collect();
    assert_eq!(
        shape,
        [
            OPEN,
            "-",
            "drive_C:",
            "drive_D:",
            STATUS,
            "-",
            QUICK_CLEAN,
            REVIEW,
            NEXT_RUN,
            PAUSE,
            "-",
            SETTINGS,
            QUIT
        ]
    );
}

#[test]
fn drives_and_status_are_only_information() {
    let mut s = snapshot();
    assert_eq!(
        find(&s, "drive_C:"),
        Some(("C: 120 GB libres de 1,0 TB".to_string(), false))
    );
    for (work, text) in [
        (Work::Idle, "Al día"),
        (Work::Syncing, "Sincronizando…"),
        (Work::Cleaning(Some(7)), "Limpieza en curso: 7 %"),
    ] {
        s.work = work;
        assert_eq!(find(&s, STATUS), Some((text.to_string(), false)));
    }
}

#[test]
fn items_to_review_appear_only_if_there_are_any() {
    let mut s = snapshot();
    assert_eq!(find(&s, REVIEW), None);
    s.review_bytes = 3 * GIB;
    assert_eq!(
        find(&s, REVIEW),
        Some(("Ver ítems para revisar (3,0 GB)".to_string(), true))
    );
}

#[test]
fn the_schedule_can_be_paused_and_resumed_only_if_it_is_on() {
    let mut s = snapshot();
    let next = |s: &Snapshot| find(s, NEXT_RUN).unwrap().0;
    assert!(next(&s).ends_with(": Desactivada"));
    assert!(!find(&s, PAUSE).unwrap().1);
    s.schedule = Schedule::On(Some("01/12/2026 13:00".to_string()));
    assert!(next(&s).ends_with(": 01/12/2026 13:00"));
    assert_eq!(
        find(&s, PAUSE),
        Some(("Pausar limpiezas programadas".to_string(), true))
    );
    s.schedule = Schedule::Paused;
    assert_eq!(
        find(&s, PAUSE),
        Some(("Reanudar limpiezas programadas".to_string(), true))
    );
}

#[test]
fn quick_clean_waits_for_the_cleanup_in_progress() {
    let mut s = snapshot();
    assert!(find(&s, QUICK_CLEAN).unwrap().1);
    s.work = Work::Cleaning(None);
    assert!(!find(&s, QUICK_CLEAN).unwrap().1);
    s.work = Work::Idle;
    s.leaving = true;
    assert!(!find(&s, QUICK_CLEAN).unwrap().1 && !find(&s, QUIT).unwrap().1);
}

#[test]
fn changing_the_language_changes_every_text_without_rebuilding_the_menu() {
    let mut es = snapshot();
    es.work = Work::Cleaning(Some(40));
    es.review_bytes = 3 * GIB;
    es.last_run_failed = true;
    let en = Snapshot {
        lang: "en",
        ..es.clone()
    };
    assert_eq!(
        en.tooltip(),
        "ScanCleaner\nC: 120 GB free of 1.0 TB\nCleaning: 40%\nThe last cleanup failed"
    );
    assert_eq!(find(&es, QUIT).unwrap().0, "Salir");
    assert_eq!(find(&en, QUIT).unwrap().0, "Exit");
    let (a, b) = (es.menu(), en.menu());
    // The tray compares both menus: each text that differs is written in place.
    assert!(same_shape(&a, &b));
    for (x, y) in a.iter().zip(&b).filter(|(x, _)| **x != Entry::Separator) {
        assert_ne!(x, y);
    }
}

#[test]
fn only_a_change_of_items_rebuilds_the_menu() {
    let (a, mut b) = (snapshot(), snapshot());
    b.work = Work::Syncing;
    assert!(same_shape(&a.menu(), &b.menu()));
    b.review_bytes = 1;
    assert!(!same_shape(&a.menu(), &b.menu()));
}
