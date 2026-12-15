//! Desktop shell. Every command delegates to `dv-core`; the shell adds only what needs the
//! OS: the app's data folder, the Downloads folder for the report, the worker binary, and a
//! timer that locks the vault when idle.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod file_dialog;
#[cfg(target_os = "macos")]
mod mac_platform;
mod os_lock;
mod secret_clipboard;
mod win_platform;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use commands::*;
use dv_core::{
    ActivityPage, AppStatus, BackupCheckView, BackupDone, BackupStatus, CaseDetail, ChatView,
    ConsultResult, ConsultationSummary, ConsultationView, Core, CoreError, CreatedVault,
    DraftBriefs, ExportCheck, ImportPreview, InterpretationResult, InterpretationView, LogoView,
    NameMatch, ParagraphVersionView, ParagraphView, ParentsOptions, Prepared, Readiness,
    ReportCheckResult, ReportCheckSetting, ReportSettings, RetentionItem, SectionResult,
    SecurityStatus, SentCursor, SentPage, SentText, SortResult, StagedBackup, StyleAnalysisResult,
    StyleImportPreview, StyleOverview, StyleProfileView, StyleSourceView, SuspectDecision,
    TemplateView, UiError, UnsavedEdit, UsageSummary, VerifyResult,
};
use dv_domain::{
    CaseInput, CaseMeta, CaseSummary, Folder, Identity, IdentityInput, InputKind, Role,
};
use tauri::{Emitter, Manager};

struct AppState {
    core: Arc<Mutex<Core>>,
    clipboard: secret_clipboard::SecretClipboard,
    /// The app's data folder: the vault, and the verified installer of an update (D-033).
    dir: PathBuf,
    /// What the AI has written so far, per request on its way (D-035): the number of words,
    /// and for a section or a consultation the text itself (D-203). In memory only, dropped
    /// when the answer arrives.
    progress: Arc<Mutex<std::collections::HashMap<String, Written>>>,
    /// A newer version fetched and verified in the background, waiting for her click (D-038).
    /// Held while it is being fetched, so two fetches never run at once.
    prepared: Arc<Mutex<Option<dv_core::update::Downloaded>>>,
    /// Where the optional name model is downloaded (next to the vault, not inside it; D-053).
    models: PathBuf,
    /// Bytes done and total while the name model downloads: `Some` from the click until the
    /// download ends, so a second click while it runs is refused (OPS-2).
    model_progress: Arc<Mutex<Option<(u64, u64)>>>,
    /// The window's × was pressed while the vault was open: the page hands over what she was
    /// typing and asks to lock, and that lock ends the program (D-218).
    closing: Arc<AtomicBool>,
    /// Reports being written and recorded now (`save_and_record`): closing waits for them.
    exporting: Arc<AtomicUsize>,
}

/// One report file being written and then recorded, counted until it is done either way.
struct Exporting(Arc<AtomicUsize>);

impl Exporting {
    fn start(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(Arc::clone(count))
    }
}

impl Drop for Exporting {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The longest closing waits for a report being written and recorded to finish.
const EXPORT_WAIT: Duration = Duration::from_secs(10);

/// Wait (a bounded time) until no report is between its file and its record.
fn wait_for_exports(count: &AtomicUsize) {
    let until = std::time::Instant::now() + EXPORT_WAIT;
    while count.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// One answer on its way: how many words, and what was written (still tagged, as it came)
/// when it is a section or a consultation, with how to show it.
#[derive(Default)]
struct Written {
    words: u32,
    text: zeroize::Zeroizing<String>,
    view: Option<Arc<dv_core::LiveView>>,
}

/// Send outside the core's lock, counting the words (and, for a section or a consultation,
/// keeping the text) as the answer arrives.
async fn transmit(
    state: &AppState,
    approval_id: String,
    out: dv_core::Outgoing,
) -> Res<(
    dv_core::Outgoing,
    Result<(serde_json::Value, bool), CoreError>,
)> {
    let progress = Arc::clone(&state.progress);
    let done = Arc::clone(&state.progress);
    let id = approval_id.clone();
    let mut out = out;
    // The view is held only here, so a lock drops (and wipes) it at once (`send_progress`).
    if let Some(view) = out.take_live() {
        if let Ok(mut p) = state.progress.lock() {
            p.insert(
                approval_id.clone(),
                Written {
                    view: Some(view),
                    ..Written::default()
                },
            );
        }
    }
    // Writing the whole report takes many minutes: the laptop must not sleep meanwhile (D-141).
    let _awake = win_platform::keep_awake();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let report = |words: u32, text: &str| {
            if let Ok(mut p) = progress.lock() {
                let w = p.entry(id.clone()).or_default();
                w.words = words;
                if w.view.is_some() {
                    // Only what is new is added; an answer that starts again starts empty.
                    if text.len() < w.text.len() {
                        w.text.clear();
                    }
                    if let Some(new) = text.get(w.text.len()..) {
                        w.text.push_str(new);
                    }
                }
            }
        };
        let r = out.transmit_with(&report);
        (out, r)
    })
    .await
    .map_err(|_| internal("send"));
    if let Ok(mut p) = done.lock() {
        p.remove(&approval_id);
    }
    result
}

/// How far a request on its way is: the words so far, and for a section or a consultation
/// the text with the case's names put back (D-203). Nothing is shown once the vault was
/// locked after it left, or while the core is busy for a moment (the next ask shows it).
#[tauri::command]
fn send_progress(state: tauri::State<'_, AppState>, approval_id: String) -> dv_core::SendProgress {
    let Ok(mut p) = state.progress.lock() else {
        return dv_core::SendProgress::default();
    };
    let Some(w) = p.get_mut(&approval_id) else {
        return dv_core::SendProgress::default();
    };
    let words = w.words;
    let Some(view) = w.view.clone() else {
        return dv_core::SendProgress {
            words,
            ..Default::default()
        };
    };
    let open = match state.core.try_lock() {
        Ok(c) => c.is_session(view.session()),
        Err(std::sync::TryLockError::WouldBlock) => {
            return dv_core::SendProgress {
                words,
                text: String::new(),
                busy: true,
            };
        }
        Err(std::sync::TryLockError::Poisoned(_)) => false,
    };
    if !open {
        // Locked since it left: the names and the text go now, not when the answer comes.
        w.view = None;
        w.text.clear();
        return dv_core::SendProgress {
            words,
            ..Default::default()
        };
    }
    dv_core::SendProgress {
        words,
        text: view.show(&w.text),
        busy: false,
    }
}

type Res<T> = Result<T, UiError>;

fn internal(what: &str) -> UiError {
    UiError {
        code: "internal".to_owned(),
        message: format!("שגיאה פנימית: {what}"),
        details: Vec::new(),
        action: dv_core::ErrorAction::Report,
    }
}

/// Run `f` on the core off the UI thread.
async fn with_core<T, F>(state: &AppState, f: F) -> Res<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Core) -> Result<T, CoreError> + Send + 'static,
{
    let core = Arc::clone(&state.core);
    tauri::async_runtime::spawn_blocking(move || {
        let mut c = core.lock().map_err(|_| internal("lock"))?;
        // Errors name the AI she chose ("Gemini עמוס מאוד כרגע").
        f(&mut c).map_err(|e| e.to_ui_for(c.ai_name()))
    })
    .await
    .map_err(|_| internal("task"))?
}

/// Long work away from the core (F2): `begin` takes what it needs under the lock, `run` does
/// the slow part on a worker thread while every other command goes on, and `finish` writes the
/// result back under the lock.
async fn off_lock<J, D, T>(
    state: &AppState,
    begin: impl FnOnce(&mut Core) -> Result<J, CoreError> + Send + 'static,
    run: impl FnOnce(J) -> D + Send + 'static,
    finish: impl FnOnce(&mut Core, D) -> Result<T, CoreError> + Send + 'static,
) -> Res<T>
where
    J: Send + 'static,
    D: Send + 'static,
    T: Send + 'static,
{
    let job = with_core(state, begin).await?;
    let done = tauri::async_runtime::spawn_blocking(move || run(job))
        .await
        .map_err(|_| internal("task"))?;
    with_core(state, move |c| finish(c, done)).await
}

/// A request prepared away from the core (D-109): read under the lock, filtered and cleared
/// on a worker while every other command goes on (typing is saved, the timer ticks), and
/// landed under the lock, where alone it becomes an approval. Begun again when what the filter
/// decides by changed in between. A worker that panicked lands nothing.
async fn prepare_off_lock(
    state: &AppState,
    begin: impl FnOnce(&mut Core) -> Result<dv_core::RequestJob, CoreError> + Send + 'static,
) -> Res<dv_core::Prepared> {
    let mut job = with_core(state, begin).await?;
    loop {
        let ran = tauri::async_runtime::spawn_blocking(move || job.run())
            .await
            .map_err(|_| internal("task"))?;
        match with_core(state, move |c| c.finish_request(ran)).await? {
            dv_core::Landed::Ready(p) => return Ok(p),
            dv_core::Landed::Again(next) => job = *next,
        }
    }
}

/// Let the name model read a case's new texts (and `extra`) while the core is free (F2),
/// before a command that filters them. Only a head start: the command reads anything still
/// missing itself, so filtering never depends on it. Nothing happens when the model is off.
async fn warm_names(state: &AppState, case_id: &str, extra: Vec<String>) {
    let core = Arc::clone(&state.core);
    let case_id = case_id.to_owned();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let job = core
            .lock()
            .ok()?
            .begin_name_hints(&case_id, &extra)
            .ok()??;
        let read = job.run();
        core.lock().ok()?.finish_name_hints(read);
        Some(())
    })
    .await;
}

/// What the request `begin` starts would have the name model read besides the materials
/// (her request, the current draft, the conversation, the approved sections, the guide…),
/// listed under the lock without the model, so [`warm_names`] reads them while the core is
/// free and `begin` does not run the model under the lock (JOBS-4). Empty when the model is
/// off or the listing fails: then the request reads what it needs itself, as before.
async fn name_texts<J>(
    state: &AppState,
    begin: impl FnOnce(&mut Core) -> Result<J, CoreError> + Send + 'static,
) -> Vec<String> {
    with_core(state, move |c| Ok(c.request_name_texts(begin)))
        .await
        .unwrap_or_default()
}

/// Next to the vault folder, never inside it. Kept small.
const CRASH_LOG: &str = "crash-log.txt";

/// The one event the window listens to. It carries no case data: only that the vault
/// locked, that the idle lock is close, or that a backup was just written.
const CORE_EVENT: &str = "core";
/// The idle warning starts this many seconds before the lock (the window shows the last 75).
const IDLE_EVENT_SECONDS: u32 = 90;

#[derive(Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum CoreEvent {
    Locked,
    IdleSoon {
        seconds: u32,
    },
    BackedUp,
    /// The window is closing: hand over what is being typed, then lock (D-218).
    Closing,
}

/// How long the page has to hand over her text and lock before the program locks and ends
/// without it (a page that does not answer must not keep the window from closing).
const CLOSE_WAIT: Duration = Duration::from_secs(3);

/// One copy of the program at a time (SHELL-3, D-218). Two copies on one vault each hold
/// their own copy of its header, so a password changed in one could be undone by the other.
const INSTANCE_LOCK: &str = "instance.lock";

/// Take the one-copy lock in the app's data folder, held until the process ends (the system
/// lets go of it then, also after a crash). `Ok(None)` when another copy holds it. A folder
/// where the lock cannot be taken at all (no such lock on that disk) does not stop the program.
fn one_copy(data: &std::path::Path) -> std::io::Result<Option<std::fs::File>> {
    std::fs::create_dir_all(data)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data.join(INSTANCE_LOCK))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// The program ends: lock the vault (keeping what she typed, D-218) and take a copied secret
/// off the clipboard (SHELL-2). Waits a little for a command still holding the core; a core
/// that stays busy is left as it is, as a crash would leave it.
fn lock_for_exit(core: &Mutex<Core>, clipboard: &secret_clipboard::SecretClipboard) {
    clipboard.clear_now();
    let until = std::time::Instant::now() + CLOSE_WAIT;
    loop {
        match core.try_lock() {
            Ok(mut c) => {
                c.lock_on_close();
                return;
            }
            Err(std::sync::TryLockError::Poisoned(p)) => {
                p.into_inner().lock_on_close();
                return;
            }
            Err(std::sync::TryLockError::WouldBlock) if std::time::Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(std::sync::TryLockError::WouldBlock) => return,
        }
    }
}
const CRASH_LOG_MAX: u64 = 64 * 1024;

/// The window opens at the size in `tauri.conf.json`. On a laptop with Windows set to 125–150 %
/// scaling, the work area (the screen without the taskbar) is smaller than that, and the window
/// opened with its right strip and its bottom bar outside the screen: such a window fills the
/// work area instead. One that already fits is left where the system put it.
fn fit_window(window: &tauri::WebviewWindow) {
    let (Ok(Some(monitor)), Ok(size)) = (window.current_monitor(), window.outer_size()) else {
        return;
    };
    let area = monitor.work_area().size;
    if size.width > area.width || size.height > area.height {
        let _ = window.maximize();
    }
}

/// A release build stops at the first panic (`panic = "abort"`), and on Windows it has no
/// console, so the program just vanished. Write where it stopped: the time, version, thread
/// and source line, and the message only when it is fixed text in the code. A message built
/// at run time could carry something from a case, so it is left out.
fn remember_crashes(path: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let fixed = info.payload().downcast_ref::<&'static str>().copied();
        let line = format!(
            "{} · v{} · thread {} · {} · {}\n",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            env!("CARGO_PKG_VERSION"),
            std::thread::current().name().unwrap_or("?"),
            info.location()
                .map_or_else(|| "?".to_owned(), |l| format!("{}:{}", l.file(), l.line())),
            fixed.unwrap_or("(message left out)"),
        );
        let too_big = std::fs::metadata(&path).is_ok_and(|m| m.len() > CRASH_LOG_MAX);
        if too_big {
            let _ = std::fs::remove_file(&path);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = f.write_all(line.as_bytes());
        }
        previous(info);
    }));
}

/// The most CPU one document's reader may use on a Mac (the app gives up on it far sooner,
/// by the clock: this bounds a reader the app could no longer stop).
#[cfg(target_os = "macos")]
const INGEST_CPU_SECONDS: u64 = 300;

fn main() {
    // Before anything holds case data: room to lock the vault's memory in RAM, and no crash
    // dump with the heap in it (D-047). The document worker below gets the same.
    let hardening = win_platform::harden_process();
    // A document worker: the same binary, started by the core for one file.
    if std::env::args().nth(1).as_deref() == Some(dv_ingest::worker::WORKER_ARG) {
        // On a Mac: ended with the app, and one document's CPU at most (D-101).
        #[cfg(target_os = "macos")]
        if let Some(code) = mac_platform::contain_worker(Some(INGEST_CPU_SECONDS)) {
            std::process::exit(code);
        }
        std::process::exit(dv_ingest::worker::worker_main());
    }
    // The name model worker (SEC2): the same binary, started by the core once per unlock with
    // the model folder, contained like the document worker. It lives for the session, so it
    // has no CPU limit; it ends with the app, or when the app closes its stdin.
    if std::env::args().nth(1).as_deref() == Some(dv_ner::worker::WORKER_ARG) {
        #[cfg(target_os = "macos")]
        if let Some(code) = mac_platform::contain_worker(None) {
            std::process::exit(code);
        }
        let dir = std::env::args().nth(2).unwrap_or_default();
        std::process::exit(dv_ner::worker::worker_main(std::path::Path::new(&dir)));
    }
    #[cfg(target_os = "macos")]
    let hardening = mac_platform::with_wire_limit(hardening);

    let result = tauri::Builder::default()
        .setup(move |app| {
            let data = app.path().app_local_data_dir()?;
            // A second copy (the icon double-clicked again while the window is minimised or
            // slow to appear) says so and ends before it touches the vault.
            match one_copy(&data) {
                Ok(Some(held)) => {
                    // Held for the life of the process.
                    std::mem::forget(held);
                }
                Ok(None) => {
                    let _ = rfd::MessageDialog::new()
                        .set_title("כספת האבחון")
                        .set_description(
                            "התוכנה כבר פתוחה. החלון שלה נמצא בשורת המשימות (או ב-Dock במק).",
                        )
                        .set_level(rfd::MessageLevel::Info)
                        .set_buttons(rfd::MessageButtons::Ok)
                        .show();
                    std::process::exit(0);
                }
                Err(_) => {}
            }
            remember_crashes(data.join(CRASH_LOG));
            // The window's own crash reports (WebView2 keeps them under its data folder) could
            // hold what was on screen. They are never sent; they are deleted at every start.
            let _ =
                std::fs::remove_dir_all(data.join("EBWebView").join("Crashpad").join("reports"));
            let dir = data.join("vault");
            std::fs::create_dir_all(&dir)?;
            // The installer of the last update has done its work.
            dv_core::update::clean(&dir);
            let models = data.join("models");
            let mut core = Core::new(&dir)
                .with_models_dir(models.clone())
                .with_memory_lock(
                    cfg!(any(windows, target_os = "macos")),
                    hardening.lock_quota_mib.is_some(),
                );
            if let Ok(exe) = std::env::current_exe() {
                core = core
                    .with_ingest_worker(exe.clone())
                    .with_name_model_worker(exe);
            }
            let core = Arc::new(Mutex::new(core));
            let clipboard = secret_clipboard::SecretClipboard::default();
            // Lock after the idle time, or after the computer slept, even when nothing is
            // clicked; a secret left on the clipboard goes with it.
            let timer = Arc::clone(&core);
            let timer_clipboard = clipboard.clone();
            let timer_window = app.get_webview_window("main");
            // The window opens protected (tauri.conf.json); this lifts it while D-039 holds.
            if let Some(w) = &timer_window {
                protect(w, true);
                fit_window(w);
            }
            let mut computer = os_lock::LockWatch::default();
            // The window learns of a lock, of the last minute before it and of a backup from
            // an event, so it never has to ask the core on a timer while she types (F3).
            let events = app.handle().clone();
            let backup_events = app.handle().clone();
            let auto_backup = AutoBackup::start(Arc::clone(&core), move || {
                let _ = backup_events.emit(CORE_EVENT, CoreEvent::BackedUp);
            });
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(15));
                // Read the clock before waiting for the core: a long command holding it must not
                // look like the computer slept.
                let now = std::time::SystemTime::now();
                let (mut locked, idle_in) = timer
                    .lock()
                    .map(|mut c| {
                        let locked = c.tick(now);
                        (locked, c.idle_lock_in())
                    })
                    .unwrap_or((false, None));
                // The computer was locked (Win+L): the vault locks with it. Asked without
                // holding the core, on every tick: asked only while the vault was open, a
                // Win+L within 15 seconds of opening it was never seen as a change (SHELL-6).
                let answer = os_lock::computer_locked();
                if computer.just_locked(answer) && !locked {
                    locked = timer.lock().is_ok_and(|mut c| c.lock_with_computer());
                }
                // A backup that is due goes by itself to the drive of the last one, on its
                // own worker: the timer never waits for a slow drive (D-119).
                if !locked {
                    auto_backup.nudge();
                }
                // A cleanup still owed at Google after turning the Drive copy off (D-099):
                // tried again after an unlock and then every 15 minutes, with the core free.
                if !locked {
                    let owed = timer.lock().ok().and_then(|mut c| c.take_drive_cleanup());
                    if let Some(cleanup) = owed {
                        commands::cleanup_in_background(Arc::clone(&timer), cleanup);
                    }
                }
                // The copy of the clinic's calendar to Google Calendar (D-202): a round a
                // little after a visit changed, or every half hour, and a cleanup still owed
                // after turning it off. Each on its own thread, with the core free.
                if !locked {
                    let (round, owed) = timer
                        .lock()
                        .map(|mut c| (c.take_calendar_sync(), c.take_calendar_cleanup()))
                        .unwrap_or((None, None));
                    if let Some(job) = round {
                        commands::sync_in_background(Arc::clone(&timer), job);
                    }
                    if let Some(cleanup) = owed {
                        commands::calendar_cleanup_in_background(Arc::clone(&timer), cleanup);
                    }
                }
                if locked {
                    timer_clipboard.clear_now();
                    if let Some(w) = &timer_window {
                        protect(w, true);
                    }
                }
                let event = if locked {
                    Some(CoreEvent::Locked)
                } else {
                    idle_in
                        .filter(|s| *s <= IDLE_EVENT_SECONDS)
                        .map(|seconds| CoreEvent::IdleSoon { seconds })
                };
                if let Some(e) = event {
                    let _ = events.emit(CORE_EVENT, e);
                }
            });
            app.manage(AppState {
                core,
                clipboard,
                dir,
                progress: Arc::default(),
                prepared: Arc::default(),
                models,
                model_progress: Arc::default(),
                closing: Arc::default(),
                exporting: Arc::default(),
            });
            Ok(())
        })
        // The window's × (or Alt+F4) while the vault is open: the page hands over what she
        // was typing and locks, and that lock ends the program (`lock`). A page that does not
        // answer in time is not waited for: the vault locks with what the core already holds.
        .on_window_event(|window, event| {
            let tauri::WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            let Some(state) = window.try_state::<AppState>() else {
                return;
            };
            let open = state.core.try_lock().map_or(true, |c| c.is_unlocked());
            if !open || state.closing.swap(true, Ordering::SeqCst) {
                return;
            }
            api.prevent_close();
            let _ = window.emit(CORE_EVENT, CoreEvent::Closing);
            let app = window.app_handle().clone();
            let exporting = Arc::clone(&state.exporting);
            std::thread::spawn(move || {
                std::thread::sleep(CLOSE_WAIT);
                wait_for_exports(&exporting);
                app.exit(0);
            });
        })
        .invoke_handler(tauri::generate_handler![
            ping,
            recent_crashes,
            app_status,
            create_vault,
            confirm_recovery_key,
            unlock,
            unlock_with_recovery,
            lock,
            touch,
            readiness,
            confirm_readiness,
            safety_net,
            instrument_approvals,
            set_instrument_status,
            critical_values,
            set_critical_values,
            security_status,
            export_security_pdf,
            export_income,
            set_send_stopped,
            usage_summary,
            set_monthly_cap,
            hold_unsaved,
            take_unsaved,
            set_api_key,
            set_model,
            set_speed,
            set_lock_minutes,
            set_practitioner,
            set_section_guide,
            draft_briefs,
            keep_draft_brief,
            section_modes,
            set_section_mode,
            set_review_always,
            set_screen_protection,
            report_settings,
            set_report_settings,
            set_report_template,
            clear_report_template,
            report_template,
            set_report_logo,
            clear_report_logo,
            report_logo,
            list_cases,
            create_case,
            create_sample_case,
            update_case,
            set_case_guide,
            set_dsm_severity,
            set_dsm_outcome,
            ados_items,
            add_ados_paragraphs,
            phrase_bank,
            add_bank_paragraphs,
            set_primary_axis,
            set_letter_left_out,
            delete_case,
            set_identities,
            case_detail,
            add_input,
            update_input,
            delete_input,
            restore_input,
            score_instruments,
            preview_scores,
            save_scores,
            score_sheet,
            paragraph_sources,
            import_document,
            preview_filter,
            decide_suspect,
            settle_foreign_tags,
            restore_auto_hidden,
            confirm_auto_hidden,
            change_role,
            prepare_section,
            prepare_from_points,
            prepare_full_draft,
            send_section,
            verify_stage_on,
            set_verify_stage,
            name_model_status,
            download_name_model,
            name_model_progress,
            set_name_model,
            prepare_verify,
            send_verify,
            report_check_setting,
            set_report_check,
            prepare_report_check,
            send_report_check,
            prepare_sort,
            prepare_sort_one,
            prepare_sort_parts,
            send_sort,
            set_input_sections,
            list_trash,
            restore_case,
            purge_case,
            folders,
            create_folder,
            rename_folder,
            move_folder,
            delete_folder,
            move_case,
            find_name_matches,
            copy_secret,
            chat,
            approve_paragraph,
            approve_section,
            approve_paragraphs,
            approve_clean_paragraphs,
            create_follow_up,
            follow_up,
            add_comparison_material,
            reject_paragraph,
            edit_paragraph,
            paragraph_versions,
            similar_paragraph,
            section_library,
            own_section_help,
            style_source_text,
            restore_paragraph_version,
            add_own_paragraph,
            prepare_consult,
            send_consult,
            consultations,
            consultation,
            delete_consultation,
            style_overview,
            import_style_source,
            save_style_source,
            discard_style_upload,
            delete_style_source,
            prepare_style_analysis,
            send_style_analysis,
            prepare_style_profile,
            send_style_profile,
            prepare_interpretations,
            send_interpretations,
            update_interpretation,
            delete_interpretation,
            save_style_draft,
            apply_style_profile,
            style_section_preview,
            approve_style_draft,
            discard_style_draft,
            restore_style_version,
            set_style_enabled,
            reset_style,
            forget_style_learning,
            accept_style_suggestion,
            dismiss_style_suggestion,
            check_export,
            left_notes,
            set_note_left,
            export_report,
            export_pdf,
            check_original,
            old_exports,
            open_old_exports,
            prepare_letter,
            letter,
            export_letter,
            print_page,
            activity,
            sent_history,
            sent_count,
            sent_text,
            mark_activity_reviewed,
            retention_due,
            keep_case_longer,
            change_password,
            new_recovery_kit,
            retire_recovery_kit,
            google_status,
            google_cancel,
            google_turn_on,
            google_turn_off,
            google_recover,
            backup_status,
            write_backup,
            choose_backup,
            check_backup,
            restore_backup,
            forget_backup,
            set_auto_backup,
            drive_backup_status,
            drive_backup_turn_on,
            drive_backup_turn_off,
            calendar_status,
            calendar_turn_on,
            calendar_turn_off,
            calendar_sync_now,
            send_message,
            check_update,
            prepare_update,
            install_update,
            open_releases_page,
            system_check,
            clinic,
            send_progress,
        ])
        .build(tauri::generate_context!());
    let Ok(app) = result else {
        std::process::exit(1);
    };
    // However the program ends (the window, ⌘Q, Windows shutting down), the vault locks first.
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(state) = handle.try_state::<AppState>() {
                wait_for_exports(&state.exporting);
                lock_for_exit(&state.core, &state.clipboard);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{one_copy, wait_for_exports, Exporting};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn closing_waits_for_a_report_between_its_file_and_its_record() {
        let count = Arc::new(AtomicUsize::new(0));
        let writing = Exporting::start(&count);
        assert_eq!(count.load(Ordering::SeqCst), 1);
        let done = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            drop(writing);
        });
        let started = std::time::Instant::now();
        wait_for_exports(&count);
        assert!(started.elapsed() >= std::time::Duration::from_millis(150));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        done.join().unwrap();
    }

    #[test]
    fn a_second_copy_of_the_program_is_refused_while_the_first_runs() {
        let dir = std::env::temp_dir().join(format!("dv-one-copy-{}", std::process::id()));
        let first = one_copy(&dir).unwrap();
        assert!(first.is_some());
        assert!(one_copy(&dir).unwrap().is_none(), "the first copy holds it");
        drop(first);
        assert!(
            one_copy(&dir).unwrap().is_some(),
            "the first copy ended: the next start opens"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
