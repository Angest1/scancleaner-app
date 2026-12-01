use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// In-memory desktop: a window, a tray and the settings.
struct Fake {
    clock: Mutex<Instant>,
    settings: Mutex<AppSettings>,
    window: AtomicBool,
    active: AtomicBool,
    cleaning: AtomicBool,
    tray: AtomicBool,
    hint_done: AtomicBool,
    calls: Mutex<Vec<&'static str>>,
}

impl Fake {
    fn new(close: CloseAction) -> Self {
        Self {
            clock: Mutex::new(Instant::now()),
            settings: Mutex::new(AppSettings {
                close_action: close,
                ..AppSettings::default()
            }),
            window: AtomicBool::new(true),
            active: AtomicBool::new(true),
            cleaning: AtomicBool::new(false),
            tray: AtomicBool::new(true),
            hint_done: AtomicBool::new(false),
            calls: Mutex::default(),
        }
    }
    fn call(&self, name: &'static str) {
        self.calls.lock().unwrap().push(name);
    }
    fn count(&self, name: &str) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| **c == name)
            .count()
    }
    fn set(&self, flag: &AtomicBool, value: bool) {
        flag.store(value, Ordering::SeqCst);
    }
}

impl Shell for Fake {
    fn now(&self) -> Instant {
        *self.clock.lock().unwrap()
    }
    fn settings(&self) -> AppSettings {
        self.settings.lock().unwrap().clone()
    }
    fn save_settings(&self, s: &AppSettings) {
        *self.settings.lock().unwrap() = s.clone();
    }
    fn has_window(&self) -> bool {
        self.window.load(Ordering::SeqCst)
    }
    fn is_active(&self) -> bool {
        self.has_window() && self.active.load(Ordering::SeqCst)
    }
    fn open_window(&self) {
        self.call(if self.has_window() { "focus" } else { "create" });
        self.set(&self.window, true);
        self.set(&self.active, true);
    }
    fn destroy_window(&self) {
        self.call("destroy");
        self.set(&self.window, false);
    }
    fn signal(&self) {
        self.call("signal");
    }
    fn set_low_priority(&self, on: bool) {
        self.call(if on { "low" } else { "normal" });
    }
    fn suspend_index(&self) {
        self.call("suspend");
    }
    fn resume_index(&self) {
        self.call("resume");
    }
    fn cleaning(&self) -> bool {
        self.cleaning.load(Ordering::SeqCst)
    }
    fn stop_after_item(&self) {
        self.call("stop");
    }
    fn claim_first_hint(&self) -> bool {
        !self.hint_done.swap(true, Ordering::SeqCst)
    }
    fn show_hint(&self) {
        self.call("hint");
    }
    fn leave(&self) {
        self.call("leave");
    }
    fn tray_available(&self) -> bool {
        self.tray.load(Ordering::SeqCst)
    }
}

fn setup(close: CloseAction) -> (Lifecycle, Fake) {
    (Lifecycle::default(), Fake::new(close))
}

#[test]
fn closing_asks_by_default_and_keeps_the_window() {
    let (lc, sh) = setup(AppSettings::default().close_action);
    for _ in 0..2 {
        // Once the window has taken the question, pressing X again just asks again.
        lc.close_requested(&sh);
        assert_eq!(lc.take_request().prompt, Some(Prompt::Close));
    }
    assert!(sh.has_window());
    assert_eq!((sh.count("leave"), sh.count("destroy")), (0, 0));
}

#[test]
fn a_window_that_does_not_answer_can_still_be_closed() {
    let (lc, sh) = setup(CloseAction::Ask);
    lc.close_requested(&sh);
    lc.close_requested(&sh);
    assert_eq!(sh.count("leave"), 0, "un doble clic en la X no debe salir");
    *sh.clock.lock().unwrap() += PROMPT_GRACE;
    lc.close_requested(&sh);
    assert_eq!(sh.count("leave"), 1);
}

#[test]
fn the_saved_action_is_followed_without_asking() {
    let (lc, sh) = setup(CloseAction::Tray);
    lc.close_requested(&sh);
    assert!(!sh.has_window() && sh.count("leave") == 0);
    assert_eq!(lc.take_request().prompt, None);

    let (lc, sh) = setup(CloseAction::Exit);
    lc.close_requested(&sh);
    assert_eq!((sh.count("leave"), sh.count("destroy")), (1, 0));
    assert_eq!(lc.take_request().prompt, None);
}

#[test]
fn the_choice_is_saved_only_if_remembered() {
    for (to_tray, remember, expected) in [
        (true, false, CloseAction::Ask),
        (false, false, CloseAction::Ask),
        (true, true, CloseAction::Tray),
        (false, true, CloseAction::Exit),
    ] {
        let (lc, sh) = setup(CloseAction::Ask);
        lc.close_choice(&sh, to_tray, remember);
        assert_eq!(sh.settings().close_action, expected);
        assert_eq!(sh.count("destroy") == 1, to_tray);
        assert_eq!(sh.count("leave") == 1, !to_tray);
    }
}

#[test]
fn without_a_tray_icon_the_app_is_never_left_hidden() {
    let (lc, sh) = setup(CloseAction::Tray);
    sh.set(&sh.tray, false);
    sh.settings.lock().unwrap().minimize_to_tray = true;
    lc.minimized(&sh);
    assert!(sh.has_window());
    lc.close_requested(&sh);
    assert_eq!((sh.count("leave"), sh.count("destroy")), (1, 0));
}

#[test]
fn minimizing_goes_to_the_tray_only_with_the_option() {
    let (lc, sh) = setup(CloseAction::Ask);
    lc.minimized(&sh);
    assert!(sh.has_window());
    sh.settings.lock().unwrap().minimize_to_tray = true;
    lc.minimized(&sh);
    assert!(!sh.has_window());
}

#[test]
fn the_hint_is_shown_once() {
    let (lc, sh) = setup(CloseAction::Tray);
    for _ in 0..3 {
        lc.to_tray(&sh);
        lc.show(&sh);
    }
    assert_eq!((sh.count("destroy"), sh.count("hint")), (3, 1));
}

#[test]
fn the_tray_destroys_the_window_and_restoring_creates_it_once() {
    let (lc, sh) = setup(CloseAction::Tray);
    lc.to_tray(&sh);
    assert_eq!(*sh.calls.lock().unwrap(), ["destroy", "low", "hint"]);
    sh.calls.lock().unwrap().clear();
    // A double click arrives as two clicks.
    lc.show(&sh);
    lc.show(&sh);
    assert_eq!(*sh.calls.lock().unwrap(), ["normal", "resume", "create"]);
}

#[test]
fn starting_in_the_tray_creates_no_window_and_shows_no_hint() {
    let (lc, sh) = setup(CloseAction::Ask);
    sh.set(&sh.window, false);
    lc.start_in_tray(&sh);
    assert_eq!(*sh.calls.lock().unwrap(), ["low"]);
    lc.show(&sh);
    assert_eq!(sh.count("create"), 1);
}

#[test]
fn showing_focuses_a_window_that_is_not_active_and_ignores_one_that_is() {
    let (lc, sh) = setup(CloseAction::Ask);
    lc.show(&sh);
    assert!(sh.calls.lock().unwrap().is_empty());
    sh.set(&sh.active, false);
    lc.show(&sh);
    assert_eq!((sh.count("focus"), sh.count("create")), (1, 0));
}

#[test]
fn opening_a_page_restores_the_window_and_hands_it_over() {
    let (lc, sh) = setup(CloseAction::Tray);
    lc.to_tray(&sh);
    lc.open_page(&sh, "dev_cleaner");
    assert!(sh.has_window());
    assert_eq!(lc.take_request().page.as_deref(), Some("dev_cleaner"));
    assert_eq!(lc.take_request(), WindowRequest::default());
}

#[test]
fn opening_a_folder_restores_the_window_and_hands_it_over_once() {
    let (lc, sh) = setup(CloseAction::Tray);
    lc.to_tray(&sh);
    lc.open_folder(&sh, r"D:\Mis cosas");
    assert!(sh.has_window());
    assert_eq!(
        lc.take_request(),
        WindowRequest {
            folder: Some(r"D:\Mis cosas".to_string()),
            ..WindowRequest::default()
        }
    );
    assert_eq!(lc.take_request(), WindowRequest::default());
    lc.set_folder(Some(r"C:\".to_string()));
    assert_eq!(lc.take_request().folder.as_deref(), Some(r"C:\"));
}

#[test]
fn the_index_is_suspended_only_if_the_option_is_off() {
    let (lc, sh) = setup(CloseAction::Tray);
    lc.to_tray(&sh);
    assert_eq!(sh.count("suspend"), 0);
    lc.show(&sh);
    sh.settings.lock().unwrap().keep_index_in_background = false;
    lc.to_tray(&sh);
    assert_eq!(sh.count("suspend"), 1);
}

#[test]
fn quitting_during_a_cleanup_asks_from_the_tray_too() {
    let (lc, sh) = setup(CloseAction::Tray);
    lc.to_tray(&sh);
    sh.set(&sh.cleaning, true);
    lc.request_quit(&sh);
    assert!(sh.has_window(), "hace falta una ventana para preguntar");
    assert_eq!(lc.take_request().prompt, Some(Prompt::QuitBusy));
    assert_eq!(sh.count("leave"), 0);
}

#[test]
fn waiting_and_stopping_leave_only_when_the_cleanup_ends() {
    for (choice, stops) in [(QuitChoice::Wait, 0), (QuitChoice::StopAfterItem, 1)] {
        let (lc, sh) = setup(CloseAction::Exit);
        sh.set(&sh.cleaning, true);
        lc.close_requested(&sh);
        lc.quit_choice(&sh, choice);
        assert_eq!((sh.count("stop"), sh.count("leave")), (stops, 0));
        assert!(lc.leaving());
        sh.set(&sh.cleaning, false);
        lc.idle(&sh);
        lc.idle(&sh);
        assert_eq!(sh.count("leave"), 1);
    }
}

#[test]
fn cancelling_the_exit_changes_nothing() {
    let (lc, sh) = setup(CloseAction::Exit);
    sh.set(&sh.cleaning, true);
    lc.close_requested(&sh);
    lc.quit_choice(&sh, QuitChoice::Wait);
    lc.quit_choice(&sh, QuitChoice::Cancel);
    sh.set(&sh.cleaning, false);
    lc.idle(&sh);
    assert_eq!((sh.count("stop"), sh.count("leave")), (0, 0));
    assert!(!lc.leaving());
}

#[test]
fn a_cleanup_that_ends_while_the_question_is_open_does_not_block_the_exit() {
    let (lc, sh) = setup(CloseAction::Exit);
    sh.set(&sh.cleaning, true);
    lc.close_requested(&sh);
    sh.set(&sh.cleaning, false);
    lc.quit_choice(&sh, QuitChoice::Wait);
    assert_eq!(sh.count("leave"), 1);
}

#[test]
fn nothing_reopens_the_window_once_leaving() {
    let (lc, sh) = setup(CloseAction::Tray);
    lc.to_tray(&sh);
    lc.request_quit(&sh);
    lc.show(&sh);
    assert!(!sh.has_window());
    assert_eq!(sh.count("leave"), 1);
}

#[test]
fn the_exit_saves_the_index_before_removing_the_icon() {
    #[derive(Default)]
    struct Steps(Mutex<Vec<&'static str>>);
    impl Steps {
        fn add(&self, step: &'static str) {
            self.0.lock().unwrap().push(step);
        }
    }
    impl ExitSteps for Steps {
        fn stop_deletions(&self) {
            self.add("deletions");
        }
        fn stop_tracking(&self) {
            self.add("tracking");
        }
        fn save_index(&self) {
            self.add("save");
        }
        fn remove_tray(&self) {
            self.add("tray");
        }
    }
    let steps = Steps::default();
    exit_sequence(&steps);
    assert_eq!(
        *steps.0.lock().unwrap(),
        ["deletions", "tracking", "save", "tray"]
    );
}
