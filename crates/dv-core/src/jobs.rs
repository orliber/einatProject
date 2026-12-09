//! Long work away from the core's lock (F2).
//!
//! The core sits behind one lock, so anything slow done under it stalls every other command:
//! saving a paragraph, the status, the 15-second timer. Each slow task is cut in three:
//!
//! 1. `begin_*` takes what the work needs, under the lock, in a moment.
//! 2. The job's `run` does the slow part (a key derivation, writing to a removable drive,
//!    reading it back) with no access to the core.
//! 3. `finish_*` writes the result back under the lock.
//!
//! A job remembers the session it began in. When the vault locked in between, `finish_*`
//! drops the result and says so: work begun for one opening of the vault never lands in
//! another. A lock also sets the jobs' [`Cancel`]: a job still running stops at its next
//! step and drops (and wipes) the texts it holds, instead of keeping them in memory until it
//! ends. The one-call versions (`Core::unlock`, `Core::write_backup`, ...) are the three
//! steps in a row, for tests and callers that hold no lock.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use dv_vault::crypto::Key32;
use dv_vault::{Argon2Params, NewSlot, Secret, Vault, VaultError};
use zeroize::{Zeroize, Zeroizing};

use crate::binding::{bound_on_disk, key_for_new_slot, key_for_opening, key_here, key_that_opens};
use crate::views::{BackupCheckView, BackupDone, CreatedVault};
use crate::{AppStatus, ComputerSeal, Core, CoreError, ErrorAction};

/// Set by a lock, for every job begun before it. Each lock starts a new one.
#[derive(Clone, Default)]
pub(crate) struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub(crate) fn set(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub(crate) fn is_set(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// What a document read holds: its text, wiped when it is dropped unused.
fn wipe(e: &mut dv_ingest::Extracted) {
    e.body.zeroize();
    e.margins.zeroize();
    for (k, v) in &mut e.metadata {
        k.zeroize();
        v.zeroize();
    }
}

/// The password or the printed kit, owned, so it can travel to the job's thread.
enum Proof {
    Password(Zeroizing<String>),
    Recovery(Zeroizing<String>),
}

impl Proof {
    fn new(current: &str, with_recovery: bool) -> Self {
        let owned = Zeroizing::new(current.to_owned());
        if with_recovery {
            Self::Recovery(owned)
        } else {
            Self::Password(owned)
        }
    }

    /// The proof as a secret; a password with this computer's key when there is one.
    fn secret<'a>(&'a self, here: Option<&'a Key32>) -> Secret<'a> {
        match self {
            Self::Password(p) => crate::binding::password_secret(p, here),
            Self::Recovery(r) => Secret::Recovery(r),
        }
    }
}

/// Opening the vault: the key derivation (Argon2id, about a second) runs in the job.
pub struct UnlockJob {
    dir: PathBuf,
    proof: Proof,
    ticket: u64,
    seal: Arc<dyn ComputerSeal>,
}

/// An opened vault (or why not), waiting for [`Core::finish_unlock`].
pub struct Unlocked {
    opened: Result<Vault, VaultError>,
    ticket: u64,
    /// The password slot was bound to this computer by this opening (D-076): said once.
    just_bound: bool,
}

impl UnlockJob {
    #[must_use]
    pub fn run(self) -> Unlocked {
        // Checked again here: a newer version may have opened the vault since (D-104).
        if let Some(v) = Vault::opened_by_newer(&self.dir) {
            return Unlocked {
                opened: Err(VaultError::NewerVersion(v)),
                ticket: self.ticket,
                just_bound: false,
            };
        }
        let mut just_bound = false;
        let opened = match &self.proof {
            Proof::Password(p) => {
                // Unsealing the key kept here takes a moment too, so it runs in the job.
                let bound = bound_on_disk(&self.dir);
                // A new password whose key was held aside and not yet promoted (the program
                // closed in between): that key opens it, and becomes the one in use.
                let opened = key_that_opens(self.seal.as_ref(), &self.dir, bound, |here| {
                    Vault::unlock_with_password_here(&self.dir, p, here)
                });
                just_bound = !bound && opened.as_ref().is_ok_and(Vault::password_bound);
                opened
            }
            Proof::Recovery(r) => Vault::unlock_with_recovery(&self.dir, r),
        };
        Unlocked {
            opened,
            ticket: self.ticket,
            just_bound,
        }
    }
}

/// A new password or a new printed kit: the proof and the new slot are made in the job.
pub struct SlotJob {
    session: u64,
    ticket: u64,
    header: dv_vault::VaultHeader,
    proof: Proof,
    /// `Some` for a new password; `None` for a new kit.
    new_password: Option<Zeroizing<String>>,
    params: Option<Argon2Params>,
    dir: PathBuf,
    seal: Arc<dyn ComputerSeal>,
}

/// The slot made by a [`SlotJob`] (or why not), and the new kit when it was one.
pub struct SlotMade {
    session: u64,
    ticket: u64,
    made: Result<(NewSlot, Option<Zeroizing<String>>), VaultError>,
    /// The new slot uses a key held aside, promoted only once the slot is written.
    key_aside: bool,
}

/// A check of her password for an irreversible step inside the session (a purge, Google on):
/// the key derivation (Argon2id, about a second) and this computer's key run in the job.
pub struct PasswordCheckJob {
    session: u64,
    ticket: u64,
    dir: PathBuf,
    password: Zeroizing<String>,
    seal: Arc<dyn ComputerSeal>,
}

/// The check's outcome, waiting for the `finish_*` of the step it is for.
pub struct PasswordChecked {
    session: u64,
    ticket: u64,
    result: Result<(), VaultError>,
}

impl PasswordCheckJob {
    #[must_use]
    pub fn run(self) -> PasswordChecked {
        // The key here as for an opening: a Windows that is only slow says to try again; a
        // key held aside for a slot written and not yet promoted is tried too.
        let result = key_that_opens(
            self.seal.as_ref(),
            &self.dir,
            bound_on_disk(&self.dir),
            |here| Vault::verify_password_here(&self.dir, &self.password, here),
        );
        PasswordChecked {
            session: self.session,
            ticket: self.ticket,
            result,
        }
    }
}

impl SlotJob {
    #[must_use]
    pub fn run(self) -> SlotMade {
        let seal = self.seal.as_ref();
        // Loaded as for an opening: a Keychain or Windows that is only slow, locked or
        // cancelled is asked once more and then says to try again, before any new key is
        // made; never "another computer" (review of #136).
        let here = match key_for_opening(seal, &self.dir, self.header.password_bound()) {
            Ok(here) => here,
            Err(e) => {
                return SlotMade {
                    session: self.session,
                    ticket: self.ticket,
                    made: Err(e),
                    key_aside: false,
                };
            }
        };
        let mut key_aside = false;
        let made = match &self.new_password {
            Some(new_password) => {
                // Calibrating the key derivation to this computer takes a moment too.
                let params = self.params.unwrap_or_else(Argon2Params::calibrate);
                // The new password is bound here, also when the kit was the proof on a
                // computer the old one was not bound to (D-076). The new key is held aside
                // until the slot is written, so the key in use is never lost to a slot
                // that was not (review of stage 5, S5).
                let fresh = if here.is_none() {
                    key_for_new_slot(seal, &self.dir).map(|(key, aside)| {
                        key_aside = aside;
                        key
                    })
                } else {
                    Ok(None)
                };
                fresh
                    .and_then(|fresh| {
                        // The proof with the key in use; where none is in use, with the one
                        // held aside, which a slot written and not promoted is bound to.
                        let key = here.as_ref().or(fresh.as_ref());
                        NewSlot::password_here(
                            &self.header,
                            self.proof.secret(key),
                            new_password,
                            params,
                            key,
                        )
                    })
                    .map(|s| (s, None))
            }
            None => NewSlot::recovery(&self.header, self.proof.secret(here.as_ref()))
                .map(|(s, k)| (s, Some(k))),
        };
        SlotMade {
            session: self.session,
            ticket: self.ticket,
            made,
            key_aside,
        }
    }
}

/// A backup: the snapshot is taken under the lock; writing it to the drive and reading it
/// back run in the job.
pub struct BackupTask {
    session: u64,
    cancel: Cancel,
    /// The header the backup holds; its key slots say which password and kit open it.
    header: dv_vault::VaultHeader,
    job: dv_vault::BackupJob,
    dest: PathBuf,
    folder: PathBuf,
    auto: bool,
    /// The encrypted copy in her Drive is on (D-099): keep the file as it was read back.
    drive: bool,
}

/// A backup written and read back (or why not), waiting for [`Core::finish_backup`].
pub struct BackupRun {
    session: u64,
    header: dv_vault::VaultHeader,
    dest: PathBuf,
    folder: PathBuf,
    auto: bool,
    done: Result<dv_vault::BackupWritten, CoreError>,
    /// The verified file, only when the Drive copy is on.
    pub(crate) file: Option<Vec<u8>>,
}

impl BackupTask {
    #[must_use]
    pub fn run(self) -> BackupRun {
        let written = if self.cancel.is_set() {
            Err(locked_meanwhile())
        } else {
            Self::write(self.job, &self.dest)
        };
        let (done, file) = match written {
            Ok((done, file)) => (Ok(done), self.drive.then_some(file)),
            Err(e) => (Err(e), None),
        };
        BackupRun {
            session: self.session,
            header: self.header,
            dest: self.dest,
            folder: self.folder,
            auto: self.auto,
            done,
            file,
        }
    }

    fn write(
        job: dv_vault::BackupJob,
        dest: &Path,
    ) -> Result<(dv_vault::BackupWritten, Vec<u8>), CoreError> {
        // The file is prepared, and later opened for its check, in a scratch folder next to
        // the vault, on the computer's own disk: a failure there is not the chosen folder's
        // (OPS-5).
        let local_disk = || {
            CoreError::Needs(
                "לא הצלחתי להכין את הגיבוי בדיסק של המחשב, שבו נמצאת הכספת. ייתכן שהדיסק של \
                 המחשב מלא: כדאי לפנות בו מקום ולנסות שוב. הכספת עצמה לא נפגעה."
                    .to_owned(),
                ErrorAction::retry(),
            )
        };
        let job = job.seal().map_err(|_| local_disk())?;
        // Under a `.part` name until it is read back and opens: a backup that failed its check
        // is not left under a backup's name, nor over an earlier good one.
        job.write_part(dest)
            .map_err(|_| {
                CoreError::Needs(
                    "לא הצלחתי לכתוב את הגיבוי לתיקייה שנבחרה. אם זה דיסק נייד, כדאי לבדוק שהוא \
                     מחובר ושיש בו מקום."
                        .to_owned(),
                    ErrorAction::retry(),
                )
            })
            .and_then(|w| {
                w.verify_keeping_file().map_err(|e| match e {
                    // Reading the file back fills no disk: a full disk here is the check's
                    // scratch copy, next to the vault.
                    VaultError::Io(io)
                        if matches!(
                            io.kind(),
                            std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded
                        ) =>
                    {
                        local_disk()
                    }
                    _ => CoreError::Needs(
                        "הגיבוי נכתב, אבל בבדיקה הוא לא נפתח כמו שצריך. כדאי לנסות שוב, ואם זה \
                         חוזר, לנסות דיסק אחר."
                            .to_owned(),
                        ErrorAction::retry(),
                    ),
                })
            })
    }
}

/// The restore drill on the chosen file: the key derivation runs in the job.
pub struct DrillJob {
    session: u64,
    dir: PathBuf,
    bytes: Vec<u8>,
    password: Zeroizing<String>,
}

/// What the drill found (or why not), waiting for [`Core::finish_check_backup`].
pub struct Drilled {
    session: u64,
    bytes: Vec<u8>,
    check: Result<dv_vault::BackupCheck, VaultError>,
}

impl DrillJob {
    #[must_use]
    pub fn run(self) -> Drilled {
        let check =
            dv_vault::drill_backup(&self.dir, &self.bytes, Secret::Password(&self.password));
        Drilled {
            session: self.session,
            bytes: self.bytes,
            check,
        }
    }
}

/// Restoring a backup on a computer with no vault: opening it runs in the job.
pub struct RestoreJob {
    dir: PathBuf,
    bytes: Vec<u8>,
    proof: Proof,
    /// A restore writes the vault folder (and removes it again when it fails), so it takes
    /// the same single place as an unlock: nothing else creates or opens a vault meanwhile.
    ticket: u64,
    seal: Arc<dyn ComputerSeal>,
}

/// The restored vault (or why not), waiting for [`Core::finish_restore`].
pub struct Restored {
    bytes: Vec<u8>,
    vault: Result<Vault, VaultError>,
    ticket: u64,
}

impl RestoreJob {
    #[must_use]
    pub fn run(self) -> Restored {
        // A failed restore removes what it wrote. The copy in her Drive is never turned on by
        // a restore (D-099): when that cannot be made sure of, the restore fails.
        let vault = Vault::restore_backup_then(
            &self.bytes,
            &self.dir,
            self.proof.secret(None),
            |v: &mut Vault| {
                crate::drive_backup::forget_on_restore(v)?;
                crate::calendar_sync::forget_on_restore(v)
            },
        )
        .map(|(mut v, _)| {
            // The backup's password slot opens anywhere; here it is bound to this
            // computer at once (D-076). Best effort: otherwise at the next opening.
            if let Proof::Password(p) = &self.proof {
                if let Some(here) = key_here(self.seal.as_ref(), &self.dir, false) {
                    let _ = v.bind_password(p, &here);
                }
            }
            v
        });
        Restored {
            bytes: self.bytes,
            vault,
            ticket: self.ticket,
        }
    }
}

/// Reading a document she brought: the isolated reader process, and OCR for a scan (many
/// seconds for a long scan), run in the job.
pub struct ReadJob {
    session: u64,
    cancel: Cancel,
    exe: Option<PathBuf>,
    ocr: Option<dv_ingest::ocr::Engine>,
    file_name: String,
    /// The file as she brought it: wiped when the job ends.
    bytes: Zeroizing<Vec<u8>>,
    /// For one of her past reports: what neutralizing it needs, done in the job too.
    style: Option<crate::style::StyleData>,
}

/// A document read (or why not), waiting for its `finish_*`.
pub struct DocumentRead {
    session: u64,
    file_name: String,
    /// Taken by `finish_*`; whatever is left (a result that lands after a lock) is wiped.
    extracted: Result<dv_ingest::Extracted, CoreError>,
    style: Option<Result<crate::style::StyleWork, CoreError>>,
}

impl Drop for DocumentRead {
    fn drop(&mut self) {
        if let Ok(e) = &mut self.extracted {
            wipe(e);
        }
    }
}

impl DocumentRead {
    /// The text read, leaving nothing behind to wipe.
    fn take(&mut self) -> Result<dv_ingest::Extracted, CoreError> {
        std::mem::replace(
            &mut self.extracted,
            Err(CoreError::Internal("taken".to_owned())),
        )
    }

    /// The text the import filters (the body; the margins and file properties are never
    /// sent), for the name model to read first. Empty when the file could not be read.
    #[must_use]
    pub fn texts(&self) -> Vec<String> {
        self.extracted
            .as_ref()
            .map(|e| vec![e.body.clone()])
            .unwrap_or_default()
    }
}

impl ReadJob {
    #[must_use]
    pub fn run(self) -> DocumentRead {
        let mut extracted = if self.cancel.is_set() {
            Err(locked_meanwhile())
        } else {
            dv_ingest::import(
                self.exe.as_deref(),
                self.ocr.as_ref(),
                &self.file_name,
                &self.bytes,
            )
            .map_err(CoreError::Read)
        };
        // Locked while it was read (OCR can take long): the text goes now, not later.
        if self.cancel.is_set() {
            if let Ok(e) = &mut extracted {
                wipe(e);
            }
            extracted = Err(locked_meanwhile());
        }
        let style = match (&self.style, &extracted) {
            (Some(data), Ok(e)) => Some(crate::style::style_work(data, &self.file_name, e)),
            _ => None,
        };
        DocumentRead {
            session: self.session,
            file_name: self.file_name,
            extracted,
            style,
        }
    }
}

/// The format of an export, with what rendering it needs.
enum ExportFormat {
    Word {
        template: Option<Vec<u8>>,
        password: Option<Zeroizing<String>>,
    },
    Pdf {
        password: Option<Zeroizing<String>>,
    },
}

/// Exporting the report: it is put together from approved paragraphs under the lock, and
/// rendered (Word or PDF, and encrypted) in the job.
pub struct ExportJob {
    session: u64,
    cancel: Cancel,
    case_id: String,
    report: WipedReport,
    check: crate::ExportCheck,
    format: ExportFormat,
    /// The parents' version (round 55), for the audit log.
    parents: bool,
    /// A letter (EX-4), by its key, for the audit log: not learned from as a final report.
    letter: Option<&'static str>,
}

/// The file's bytes (or why not), waiting for [`Core::finish_export`].
pub struct Exported {
    session: u64,
    case_id: String,
    check: crate::ExportCheck,
    pdf: bool,
    protected: bool,
    parents: bool,
    letter: Option<&'static str>,
    /// The report as a file, wiped if it is dropped unsaved (it landed after a lock).
    bytes: Result<Zeroizing<Vec<u8>>, CoreError>,
}

/// An export taken from the core and not yet recorded (see [`Core::take_export`]): what goes
/// into the audit log once its file is written. Holds no words of the report, only the
/// case's id and the file's fingerprint.
#[derive(Debug)]
pub struct ExportRecord {
    session: u64,
    case_id: String,
    meta: serde_json::Value,
    letter: bool,
}

pub(crate) fn export_error(e: dv_export::ExportError) -> CoreError {
    match e {
        dv_export::ExportError::WeakPassword => CoreError::Refused(format!(
            "סיסמה לקובץ צריכה להיות באורך {} תווים לפחות.",
            dv_export::MIN_PASSWORD_CHARS
        )),
        dv_export::ExportError::Template(m)
        | dv_export::ExportError::Pdf(m)
        | dv_export::ExportError::Image(m) => CoreError::Refused(m),
        other => CoreError::Internal(other.to_string()),
    }
}

impl Exported {
    /// The file was made (not dropped because the vault locked while it was).
    #[must_use]
    pub fn rendered(&self) -> bool {
        self.bytes.is_ok()
    }
}

/// The report's texts, wiped when the job ends: after `run`, or if the job is dropped before it
/// ran (a lock in between).
struct WipedReport(dv_export::Report);

impl std::ops::Deref for WipedReport {
    type Target = dv_export::Report;
    fn deref(&self) -> &dv_export::Report {
        &self.0
    }
}

impl Drop for WipedReport {
    fn drop(&mut self) {
        self.0.wipe();
    }
}

impl ExportJob {
    #[must_use]
    pub fn run(mut self) -> Exported {
        let (pdf, protected, bytes) = self.render();
        // The report's texts (names, paragraphs, scores) are not needed once the file is made.
        self.report.0.wipe();
        // Locked while it was rendered: the file is wiped now, and nothing is saved.
        let bytes = if self.cancel.is_set() {
            Err(locked_meanwhile())
        } else {
            bytes.map(Zeroizing::new)
        };
        Exported {
            session: self.session,
            case_id: self.case_id,
            check: self.check,
            pdf,
            protected,
            parents: self.parents,
            letter: self.letter,
            bytes,
        }
    }

    fn render(&self) -> (bool, bool, Result<Vec<u8>, CoreError>) {
        if self.cancel.is_set() {
            let pdf = matches!(self.format, ExportFormat::Pdf { .. });
            return (pdf, false, Err(locked_meanwhile()));
        }
        match &self.format {
            ExportFormat::Word { template, password } => {
                let docx = match template {
                    Some(t) => dv_export::render_with_template(&self.report, t),
                    None => dv_export::render(&self.report),
                }
                .map_err(export_error);
                let bytes = docx.and_then(|d| match password {
                    Some(pw) => {
                        let d = Zeroizing::new(d);
                        dv_export::encrypt(&d, pw).map_err(export_error)
                    }
                    None => Ok(d),
                });
                (false, password.is_some(), bytes)
            }
            ExportFormat::Pdf { password } => {
                let bytes = crate::system_fonts(&self.report.font)
                    .ok_or_else(|| {
                        CoreError::Refused(
                            "לא נמצא במחשב גופן עברי ליצירת PDF (למשל David או Arial).".to_owned(),
                        )
                    })
                    .and_then(|(regular, bold)| {
                        dv_export::render_pdf(
                            &self.report,
                            dv_export::PdfFonts {
                                regular: &regular,
                                bold: bold.as_deref(),
                            },
                            password.as_deref().map(String::as_str),
                        )
                        .map_err(export_error)
                    });
                (true, password.is_some(), bytes)
            }
        }
    }
}

/// The jobs carry passwords and keys: their debug form names only the kind.
macro_rules! opaque_debug {
    ($($t:ty),*) => {$(
        impl std::fmt::Debug for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(stringify!($t))
            }
        }
    )*};
}
opaque_debug!(
    UnlockJob,
    Unlocked,
    SlotJob,
    SlotMade,
    PasswordCheckJob,
    PasswordChecked,
    BackupTask,
    BackupRun,
    DrillJob,
    Drilled,
    RestoreJob,
    Restored,
    ReadJob,
    DocumentRead,
    ExportJob,
    Exported
);

/// The vault locked while the work ran: its result is dropped.
fn locked_meanwhile() -> CoreError {
    CoreError::Needs(
        "הכספת ננעלה באמצע. אפשר לפתוח אותה ולנסות שוב.".to_owned(),
        ErrorAction::Unlock,
    )
}

impl Core {
    pub(crate) fn same_session(&self, session: u64) -> Result<(), CoreError> {
        if self.vault.is_none() {
            return Err(CoreError::Locked);
        }
        if self.session != session {
            return Err(locked_meanwhile());
        }
        Ok(())
    }

    // ------------------------------------------------------------ unlock

    pub fn begin_unlock(&mut self, password: &str) -> Result<UnlockJob, CoreError> {
        self.refuse_cloud()?;
        self.refuse_newer_vault()?;
        self.check_backoff()?;
        let ticket = self.claim_secret_work()?;
        Ok(UnlockJob {
            dir: self.dir.clone(),
            ticket,
            proof: Proof::new(password, false),
            seal: Arc::clone(&self.computer_seal),
        })
    }

    pub fn begin_unlock_with_recovery(&mut self, typed: &str) -> Result<UnlockJob, CoreError> {
        self.refuse_cloud()?;
        self.refuse_newer_vault()?;
        self.check_backoff()?;
        let ticket = self.claim_secret_work()?;
        Ok(UnlockJob {
            dir: self.dir.clone(),
            ticket,
            proof: Proof::new(typed, true),
            seal: Arc::clone(&self.computer_seal),
        })
    }

    /// Keep the opened vault. When one is already open (an opening that came back after the
    /// stale wait), this one is dropped, which wipes its keys, without writing anything: the
    /// vault already open stays as it is.
    pub fn finish_unlock(&mut self, opened: Unlocked) -> Result<AppStatus, CoreError> {
        self.release_secret_work(opened.ticket);
        if self.vault.is_some() {
            drop(opened);
            return Ok(self.status());
        }
        let just_bound = opened.just_bound;
        let status = self.after_unlock(opened.opened, true)?;
        if !just_bound {
            return Ok(status);
        }
        // An older vault bound at this opening: said once, with what to keep (review of
        // stage 5, S1).
        self.since_last = Some(match self.since_last.take() {
            Some(before) => format!("{before} {}", crate::binding::JUST_BOUND),
            None => crate::binding::JUST_BOUND.to_owned(),
        });
        Ok(self.status())
    }

    pub fn unlock(&mut self, password: &str) -> Result<AppStatus, CoreError> {
        let job = self.begin_unlock(password)?;
        self.finish_unlock(job.run())
    }

    pub fn unlock_with_recovery(&mut self, recovery_key: &str) -> Result<AppStatus, CoreError> {
        let job = self.begin_unlock_with_recovery(recovery_key)?;
        self.finish_unlock(job.run())
    }

    // ------------------------------------------------------------ password and kit

    /// A new password. Old backups keep opening with the old one, so a new backup is asked for.
    pub fn begin_change_password(
        &mut self,
        current: &str,
        with_recovery: bool,
        new_password: &str,
    ) -> Result<SlotJob, CoreError> {
        self.check_backoff()?;
        // The policy first, so a weak password is refused before any slow work.
        dv_vault::password::check_policy(new_password).map_err(VaultError::Policy)?;
        let header = self.vault_ref()?.header_copy();
        let ticket = self.claim_secret_work()?;
        Ok(SlotJob {
            session: self.session,
            ticket,
            header,
            proof: Proof::new(current, with_recovery),
            new_password: Some(Zeroizing::new(new_password.to_owned())),
            params: self.argon,
            dir: self.dir.clone(),
            seal: Arc::clone(&self.computer_seal),
        })
    }

    pub fn finish_change_password(&mut self, made: SlotMade) -> Result<(), CoreError> {
        self.finish_slot(made).map(|_| ())
    }

    pub fn change_password(
        &mut self,
        current: &str,
        with_recovery: bool,
        new_password: &str,
    ) -> Result<(), CoreError> {
        let job = self.begin_change_password(current, with_recovery, new_password)?;
        self.finish_change_password(job.run())
    }

    /// A new printed kit; the old one stops opening the vault (not old backups).
    pub fn begin_new_recovery_kit(
        &mut self,
        current: &str,
        with_recovery: bool,
    ) -> Result<SlotJob, CoreError> {
        self.check_backoff()?;
        let header = self.vault_ref()?.header_copy();
        let ticket = self.claim_secret_work()?;
        Ok(SlotJob {
            session: self.session,
            ticket,
            header,
            proof: Proof::new(current, with_recovery),
            new_password: None,
            params: None,
            dir: self.dir.clone(),
            seal: Arc::clone(&self.computer_seal),
        })
    }

    pub fn finish_new_recovery_kit(&mut self, made: SlotMade) -> Result<CreatedVault, CoreError> {
        let kit = self
            .finish_slot(made)?
            .ok_or_else(|| CoreError::Internal("no kit".to_owned()))?;
        Ok(CreatedVault {
            recovery_key: kit.to_string(),
        })
    }

    /// Retiring the kit leaves Google and the backups as the only ways in (D-103), so it is
    /// refused unless Google sign-in works on this computer and a backup is newer than the
    /// last change of the password or kit. Checked before the proof, so nothing is tried.
    pub fn retire_recovery_kit_ready(
        &mut self,
        keys: &dyn crate::google::ComputerKeys,
    ) -> Result<(), CoreError> {
        let google_on = self.google_status(keys).on;
        self.retire_ready_given(google_on)
    }

    /// The two conditions, with whether Google works here already known (tests cannot build
    /// a version with a Google registration, so they give it here).
    pub(crate) fn retire_ready_given(&mut self, google_on: bool) -> Result<(), CoreError> {
        if !google_on {
            return Err(CoreError::Needs(
                "קודם מפעילים כניסה עם גוגל במחשב הזה: בלי ערכה ובלי גוגל, סיסמה שנשכחה = אין דרך להיכנס."
                    .to_owned(),
                ErrorAction::settings("security"),
            ));
        }
        let backup = self.backup_status()?;
        if backup.last_at.is_none() || backup.secret_changed {
            return Err(CoreError::Needs(
                "קודם גיבוי עדכני לדיסק נייד: הוא מה שפותח את הכספת במחשב אחר.".to_owned(),
                ErrorAction::settings("backup"),
            ));
        }
        Ok(())
    }

    /// Step 1 of retiring the kit: the conditions above, then the same work as a new kit.
    pub fn begin_retire_recovery_kit(
        &mut self,
        current: &str,
        with_recovery: bool,
        keys: &dyn crate::google::ComputerKeys,
    ) -> Result<SlotJob, CoreError> {
        self.retire_recovery_kit_ready(keys)?;
        self.begin_new_recovery_kit(current, with_recovery)
    }

    /// The kit she has stops opening the vault, and no new one is shown (D-103): the slot gets
    /// a key nobody holds. Old backups still open with the old kit, as after a new kit.
    pub fn finish_retire_recovery_kit(&mut self, made: SlotMade) -> Result<(), CoreError> {
        let kit = self
            .finish_slot(made)?
            .ok_or_else(|| CoreError::Internal("no kit".to_owned()))?;
        drop(kit);
        Ok(())
    }

    pub fn new_recovery_kit(
        &mut self,
        current: &str,
        with_recovery: bool,
    ) -> Result<CreatedVault, CoreError> {
        let job = self.begin_new_recovery_kit(current, with_recovery)?;
        self.finish_new_recovery_kit(job.run())
    }

    fn finish_slot(&mut self, made: SlotMade) -> Result<Option<Zeroizing<String>>, CoreError> {
        self.release_secret_work(made.ticket);
        self.same_session(made.session)?;
        let (slot, kit) = match made.made {
            Ok(m) => m,
            Err(e) => {
                self.count_failure(&e);
                return Err(e.into());
            }
        };
        self.vault_mut()?.apply_slot(slot).map_err(|e| match e {
            // Changed twice at once: the other change stands, and this one can be done again.
            VaultError::Integrity(_) => CoreError::Needs(
                "הסיסמה או הערכה השתנו בינתיים. אפשר לנסות שוב.".to_owned(),
                ErrorAction::retry(),
            ),
            other => other.into(),
        })?;
        if made.key_aside {
            self.promote_password_key();
        }
        self.failed_unlocks = 0;
        self.mark_secret_changed()?;
        Ok(kit)
    }

    // ------------------------------------------------------------ password check

    /// A check of her password away from the lock, for a step that is then done under it
    /// (`finish_password_check` first). One at a time, like an opening.
    pub(crate) fn begin_password_check(
        &mut self,
        password: &str,
    ) -> Result<PasswordCheckJob, CoreError> {
        self.check_backoff()?;
        self.vault_ref()?;
        let ticket = self.claim_secret_work()?;
        Ok(PasswordCheckJob {
            session: self.session,
            ticket,
            dir: self.dir.clone(),
            password: Zeroizing::new(password.to_owned()),
            seal: Arc::clone(&self.computer_seal),
        })
    }

    /// The outcome: a wrong password counts toward the wait, as at unlock; a check begun
    /// before a lock stands for nothing after it.
    pub(crate) fn finish_password_check(
        &mut self,
        checked: PasswordChecked,
    ) -> Result<(), CoreError> {
        self.release_secret_work(checked.ticket);
        self.same_session(checked.session)?;
        if let Err(e) = checked.result {
            self.count_failure(&e);
            return Err(e.into());
        }
        self.failed_unlocks = 0;
        Ok(())
    }

    // ------------------------------------------------------------ backup

    /// Check where the backup goes and take the snapshot. Writing it out is the task's.
    pub fn begin_backup(&mut self, dest: &Path) -> Result<BackupTask, CoreError> {
        let (dest, folder) = self.backup_destination(dest)?;
        let header = self.vault_ref()?.header_copy();
        let job = self.vault_mut()?.begin_backup()?;
        Ok(BackupTask {
            session: self.session,
            cancel: self.cancel.clone(),
            header,
            job,
            dest,
            folder,
            auto: false,
            drive: self.drive_backup_on(),
        })
    }

    /// Record a backup that was written and read back: it counts from now on.
    pub fn finish_backup(&mut self, run: BackupRun) -> Result<BackupDone, CoreError> {
        self.finish_backup_for_drive(run).0
    }

    /// As [`Core::finish_backup`], and when the encrypted copy in her Drive is on, what to
    /// upload with the core free ([`crate::drive_backup::DriveUpload::run`]). The local backup
    /// is recorded first and stands whatever happens to the upload (D-099).
    pub fn finish_backup_for_drive(
        &mut self,
        mut run: BackupRun,
    ) -> (
        Result<BackupDone, CoreError>,
        Option<crate::drive_backup::DriveUpload>,
    ) {
        let file = run.file.take();
        let session = run.session;
        // A password or kit changed while it was written: this backup opens only with the old
        // one, which may be why it was changed. It stays on her drive, and never goes up.
        let current = self
            .vault_ref()
            .is_ok_and(|v| v.header_copy().slots == run.header.slots);
        let done = self.finish_backup_only(run);
        let upload = match (&done, file) {
            (Ok(d), Some(file)) if current => self.begin_drive_upload(session, d.created_at, file),
            _ => None,
        };
        (done, upload)
    }

    fn finish_backup_only(&mut self, run: BackupRun) -> Result<BackupDone, CoreError> {
        let auto = run.auto;
        let result = self.record_backup(run);
        // A failed automatic backup waits before the next try (`auto_backup_tried`).
        if auto && result.is_ok() {
            self.auto_backup_tried = None;
        }
        result
    }

    fn record_backup(&mut self, run: BackupRun) -> Result<BackupDone, CoreError> {
        let done = run.done?;
        self.same_session(run.session)?;
        self.vault_mut()?.finish_backup(&done)?;
        // A password or kit changed while it was written: the backup still opens only with the
        // old one, so the reminder to make a new backup stays.
        let current = self.vault_ref()?.header_copy().slots == run.header.slots;
        self.backup_recorded(&run.folder, done.info.created_at, current)?;
        if run.auto {
            let vault_id = self.vault_ref()?.vault_id().to_owned();
            crate::backup::prune_auto_backups(&run.folder, &vault_id);
        }
        Ok(BackupDone {
            path: run.dest.display().to_string(),
            bytes: done.info.bytes,
            created_at: done.info.created_at,
        })
    }

    /// Write a backup to `dest` (chosen by Einat in the "Save as" window).
    pub fn write_backup(&mut self, dest: &Path) -> Result<BackupDone, CoreError> {
        let task = self.begin_backup(dest)?;
        self.finish_backup(task.run())
    }

    /// Called by the shell's timer. When a backup is due, the vault has cases, the automatic
    /// backup is on, and the folder of the last backup is there (the removable drive is
    /// connected), take one for that folder. `None` when nothing is due.
    ///
    /// The first backup is always hers: it chooses the folder, and the checks of
    /// `write_backup` (not in the cloud, not next to the vault) apply to every automatic one.
    pub fn begin_auto_backup(&mut self) -> Result<Option<BackupTask>, CoreError> {
        let Some(dir) = self.auto_backup_due()? else {
            return Ok(None);
        };
        self.auto_backup_tried = Some(std::time::Instant::now());
        let vault_id = self.vault_ref()?.vault_id().to_owned();
        let mut task = self.begin_backup(&dir.join(crate::backup::auto_backup_file_name(
            crate::dates::unix_now(),
            &vault_id,
        )))?;
        task.auto = true;
        Ok(Some(task))
    }

    pub fn auto_backup(&mut self) -> Result<Option<BackupDone>, CoreError> {
        match self.begin_auto_backup()? {
            Some(task) => self.finish_backup(task.run()).map(Some),
            None => Ok(None),
        }
    }

    // ------------------------------------------------------------ drill and restore

    /// Restore drill: open the chosen backup in a scratch folder with the password, count what
    /// it holds, and remove it again. Proves both the file and the password work.
    pub fn begin_check_backup(&mut self, password: &str) -> Result<DrillJob, CoreError> {
        self.check_backoff()?;
        let bytes = self.take_staged()?;
        let vault_id = match self.vault_ref() {
            Ok(v) => v.vault_id().to_owned(),
            Err(e) => {
                self.staged_backup = Some(bytes);
                return Err(e);
            }
        };
        match dv_vault::peek_backup(&bytes) {
            Ok(p) if p.vault_id == vault_id => {}
            Ok(_) => {
                self.staged_backup = Some(bytes);
                return Err(CoreError::Refused(
                    "זה גיבוי של כספת אחרת, לא של הכספת הזו.".to_owned(),
                ));
            }
            Err(e) => {
                self.staged_backup = Some(bytes);
                return Err(e.into());
            }
        }
        Ok(DrillJob {
            session: self.session,
            dir: self.dir.clone(),
            bytes,
            password: Zeroizing::new(password.to_owned()),
        })
    }

    pub fn finish_check_backup(&mut self, drilled: Drilled) -> Result<BackupCheckView, CoreError> {
        self.same_session(drilled.session)?;
        let check = match drilled.check {
            Ok(check) => check,
            Err(e) => {
                // Put back, so Einat can try another password.
                self.count_failure(&e);
                self.staged_backup = Some(drilled.bytes);
                return Err(e.into());
            }
        };
        self.failed_unlocks = 0;
        let v = self.vault_mut()?;
        v.record_drill(&check)?;
        self.drill_recorded()?;
        Ok(BackupCheckView {
            created_at: check.created_at,
            cases: check.cases,
            integrity_ok: check.integrity_ok,
        })
    }

    pub fn check_staged_backup(&mut self, password: &str) -> Result<BackupCheckView, CoreError> {
        let job = self.begin_check_backup(password)?;
        self.finish_check_backup(job.run())
    }

    /// On a computer with no vault: restore the chosen backup and open it.
    pub fn begin_restore(
        &mut self,
        password: Option<&str>,
        recovery_key: Option<&str>,
    ) -> Result<RestoreJob, CoreError> {
        self.refuse_cloud()?;
        self.check_backoff()?;
        if Vault::exists(&self.dir) {
            return Err(CoreError::Refused(
                "כבר יש כספת במחשב הזה. שחזור מגיבוי נעשה רק במחשב בלי כספת, כדי לא לדרוס עבודה."
                    .to_owned(),
            ));
        }
        let proof = match (password, recovery_key) {
            (Some(p), _) => Proof::new(p, false),
            (None, Some(r)) => Proof::new(r, true),
            (None, None) => return Err(CoreError::Refused("צריך סיסמה או ערכת שחזור.".to_owned())),
        };
        let bytes = self.take_staged()?;
        let ticket = match self.claim_secret_work() {
            Ok(t) => t,
            Err(e) => {
                self.staged_backup = Some(bytes);
                return Err(e);
            }
        };
        Ok(RestoreJob {
            dir: self.dir.clone(),
            bytes,
            proof,
            ticket,
            seal: Arc::clone(&self.computer_seal),
        })
    }

    pub fn finish_restore(&mut self, restored: Restored) -> Result<AppStatus, CoreError> {
        self.release_secret_work(restored.ticket);
        if restored.vault.is_err() {
            // Put back unless it succeeded, so Einat can try another password.
            self.staged_backup = Some(restored.bytes);
        }
        if self.vault.is_some() {
            drop(restored.vault);
            return Ok(self.status());
        }
        // No recycle-bin purge now: a restore is often how a mistaken deletion is undone.
        // after_unlock counts a wrong secret.
        self.after_unlock(restored.vault, false)
    }

    pub fn restore_staged_backup(
        &mut self,
        password: Option<&str>,
        recovery_key: Option<&str>,
    ) -> Result<AppStatus, CoreError> {
        let job = self.begin_restore(password, recovery_key)?;
        self.finish_restore(job.run())
    }

    // ------------------------------------------------------------ documents

    fn read_job(&self, file_name: &str, bytes: Vec<u8>) -> ReadJob {
        ReadJob {
            session: self.session,
            cancel: self.cancel.clone(),
            exe: self.ingest_exe.clone(),
            ocr: self.ocr.clone(),
            file_name: file_name.to_owned(),
            bytes: Zeroizing::new(bytes),
            style: None,
        }
    }

    /// A document for a case: read in the job, then shown with what would be stored and
    /// hidden ([`Core::finish_import_document`]).
    pub fn begin_import_document(
        &mut self,
        case_id: &str,
        file_name: &str,
        bytes: Vec<u8>,
    ) -> Result<ReadJob, CoreError> {
        self.vault_ref()?.case_meta(case_id)?;
        Ok(self.read_job(file_name, bytes))
    }

    pub fn finish_import_document(
        &mut self,
        case_id: &str,
        mut read: DocumentRead,
    ) -> Result<crate::ImportPreview, CoreError> {
        self.same_session(read.session)?;
        let extracted = read.take()?;
        self.preview_extracted(case_id, &read.file_name, extracted)
    }

    /// Read a document and show what would be stored and hidden. Nothing is saved until the
    /// psychologist confirms (then the UI calls [`Core::add_input`] with the reviewed text).
    pub fn import_document(
        &mut self,
        case_id: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<crate::ImportPreview, CoreError> {
        let job = self.begin_import_document(case_id, file_name, bytes.to_vec())?;
        self.finish_import_document(case_id, job.run())
    }

    /// One of her past reports, for her style: read in the job, then split and neutralized
    /// ([`Core::finish_import_style_source`]).
    pub fn begin_import_style_source(
        &mut self,
        file_name: &str,
        bytes: Vec<u8>,
    ) -> Result<ReadJob, CoreError> {
        self.style_room()?;
        let mut job = self.read_job(file_name, bytes);
        job.style = Some(self.style_data()?);
        Ok(job)
    }

    pub fn finish_import_style_source(
        &mut self,
        mut read: DocumentRead,
    ) -> Result<crate::StyleImportPreview, CoreError> {
        self.same_session(read.session)?;
        self.style_room()?;
        let extracted = read.take()?;
        let work = match read.style.take() {
            Some(work) => work?,
            None => crate::style::style_work(&self.style_data()?, &read.file_name, &extracted)?,
        };
        self.stage_style(work, &read.file_name, &extracted)
    }

    /// Read a past report and show what would be kept. Nothing is stored until she confirms
    /// with [`Core::save_style_source`].
    pub fn import_style_source(
        &mut self,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<crate::StyleImportPreview, CoreError> {
        let job = self.begin_import_style_source(file_name, bytes.to_vec())?;
        self.finish_import_style_source(job.run())
    }

    // ------------------------------------------------------------ export

    /// The report from approved paragraphs, with real names, and what stops the export.
    fn export_job(
        &mut self,
        case_id: &str,
        format: ExportFormat,
        parents: Option<crate::ParentsOptions>,
        appendix: bool,
    ) -> Result<ExportJob, CoreError> {
        let (mut report, check) = match parents {
            Some(options) => self.build_parents_report(case_id, options)?,
            None => self.build_report(case_id)?,
        };
        // The score tables' appendix only when she ticks it, each time (Einat, 2026-12-09):
        // without it, the tables built for the count in the dialog are wiped, not printed.
        if !appendix {
            let mut gone = dv_export::Report {
                tables: std::mem::take(&mut report.tables),
                ..dv_export::Report::default()
            };
            gone.wipe();
        }
        if !check.blocking.is_empty() {
            return Err(CoreError::Refused(check.blocking.join(" · ")));
        }
        Ok(ExportJob {
            session: self.session,
            cancel: self.cancel.clone(),
            case_id: case_id.to_owned(),
            report: WipedReport(report),
            check,
            format,
            parents: parents.is_some(),
            letter: None,
        })
    }

    /// The Word file. Refused while anything blocks; with a password it is encrypted
    /// (ECMA-376 Agile, AES-256), the way Word protects files.
    pub fn begin_export_report(
        &mut self,
        case_id: &str,
        password: Option<&str>,
    ) -> Result<ExportJob, CoreError> {
        self.begin_export_report_as(case_id, password, None, false)
    }

    /// The Word file, full or (with `parents`) the parents' version (round 55, D-095), with
    /// the score tables' appendix only when `appendix` (off unless she ticks it).
    pub fn begin_export_report_as(
        &mut self,
        case_id: &str,
        password: Option<&str>,
        parents: Option<crate::ParentsOptions>,
        appendix: bool,
    ) -> Result<ExportJob, CoreError> {
        let template = self.template_bytes()?;
        self.export_job(
            case_id,
            ExportFormat::Word {
                template,
                password: password.map(|p| Zeroizing::new(p.to_owned())),
            },
            parents,
            appendix,
        )
    }

    /// The report as a locked PDF (EX-3, D-049): it can be printed but not changed, and its
    /// SHA-256 goes into the audit log so a copy can be checked later. With `password` it
    /// opens only with it; without one it opens for anyone (D-081).
    pub fn begin_export_pdf(
        &mut self,
        case_id: &str,
        password: Option<&str>,
    ) -> Result<ExportJob, CoreError> {
        self.begin_export_pdf_as(case_id, password, None, false)
    }

    /// The locked PDF, full or (with `parents`) the parents' version (round 55, D-095), with
    /// the score tables' appendix only when `appendix`.
    pub fn begin_export_pdf_as(
        &mut self,
        case_id: &str,
        password: Option<&str>,
        parents: Option<crate::ParentsOptions>,
        appendix: bool,
    ) -> Result<ExportJob, CoreError> {
        self.export_job(
            case_id,
            ExportFormat::Pdf {
                password: password
                    .filter(|p| !p.is_empty())
                    .map(|p| Zeroizing::new(p.to_owned())),
            },
            parents,
            appendix,
        )
    }

    /// The short letter (EX-4) as a Word file, in her template when she has one: put together
    /// under the lock, rendered (and encrypted) in the job, like the report (D-120).
    pub fn begin_export_letter(
        &mut self,
        case_id: &str,
        audience: &str,
        password: Option<&str>,
    ) -> Result<ExportJob, CoreError> {
        let (letter, doc, check) = self.letter_doc(case_id, audience)?;
        let template = self.template_bytes()?;
        Ok(ExportJob {
            session: self.session,
            cancel: self.cancel.clone(),
            case_id: case_id.to_owned(),
            report: WipedReport(doc),
            check,
            format: ExportFormat::Word {
                template,
                password: password
                    .filter(|p| !p.is_empty())
                    .map(|p| Zeroizing::new(p.to_owned())),
            },
            parents: false,
            letter: Some(letter.key()),
        })
    }

    /// Record the export with the file's fingerprint (Word, PDF or letter alike, so "check
    /// the original" knows every file she gave out, D-120) and learn from the final report.
    /// Returns the file's bytes and the check, whose file name has no child's name in it.
    /// For callers that write no file themselves; one that does takes the bytes with
    /// [`Core::take_export`] and records with [`Core::record_export`] once the file is saved.
    pub fn finish_export(
        &mut self,
        exported: Exported,
    ) -> Result<(Vec<u8>, crate::ExportCheck), CoreError> {
        let (bytes, check, record) = self.take_export(exported)?;
        self.record_export(record)?;
        Ok((bytes, check))
    }

    /// The file's bytes and the check, with nothing recorded yet: an export is written to the
    /// audit log, and learned from, only once its file is on the disk (EXPORT-6, JOBS-5), by
    /// [`Core::record_export`].
    pub fn take_export(
        &mut self,
        exported: Exported,
    ) -> Result<(Vec<u8>, crate::ExportCheck, ExportRecord), CoreError> {
        self.same_session(exported.session)?;
        // Moved out, not copied: no second copy is left to wipe.
        let bytes = std::mem::take(&mut *exported.bytes?);
        let sha256 = dv_vault::crypto::sha256_hex(&bytes);
        let meta = match exported.letter {
            Some(letter) => serde_json::json!({
                "protected": exported.protected,
                "letter": letter,
                "sha256": sha256,
            }),
            None if exported.pdf => serde_json::json!({
                "protected": exported.protected,
                "pdf": true,
                "sha256": sha256,
                "sections": exported.check.included_sections,
                "parents": exported.parents,
            }),
            None => serde_json::json!({
                "protected": exported.protected,
                "sha256": sha256,
                "sections": exported.check.included_sections,
                "parents": exported.parents,
            }),
        };
        let record = ExportRecord {
            session: exported.session,
            case_id: exported.case_id,
            meta,
            letter: exported.letter.is_some(),
        };
        Ok((bytes, exported.check, record))
    }

    /// After the file was written: the export goes into the audit log with its fingerprint,
    /// and a report (not a letter) is learned from as final. Refused when the vault locked
    /// since [`Core::take_export`]; the caller then removes the file it wrote.
    pub fn record_export(&mut self, record: ExportRecord) -> Result<(), CoreError> {
        self.same_session(record.session)?;
        self.vault_mut()?.record(
            dv_vault::AuditEvent::Export,
            Some(&record.case_id),
            &record.meta,
        )?;
        // A letter is not the report: its paragraphs teach nothing about her style.
        if !record.letter {
            self.learn_from_final(&record.case_id);
        }
        Ok(())
    }

    pub fn export_report(
        &mut self,
        case_id: &str,
        password: Option<&str>,
    ) -> Result<Vec<u8>, CoreError> {
        let job = self.begin_export_report(case_id, password)?;
        self.finish_export(job.run()).map(|(b, _)| b)
    }

    pub fn export_pdf(
        &mut self,
        case_id: &str,
        password: Option<&str>,
    ) -> Result<Vec<u8>, CoreError> {
        let job = self.begin_export_pdf(case_id, password)?;
        self.finish_export(job.run()).map(|(b, _)| b)
    }
}
