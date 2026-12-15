//! Shapes the UI receives. Names appear here only for local display.

use dv_ai::ProposedParagraph;
use dv_domain::{CaseInput, CaseMeta, DraftStatus, Identity, InputKind, Role};
use dv_privacy::{AutoHidden, BlockReason, Checks, Segment, Suspect};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Version of the IPC contract. Bump on any breaking change to a command.
pub const IPC_VERSION: u32 = 1;

/// Reply to the `ping` command: proves the UI is talking to the Rust core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PingResponse {
    pub ipc_version: u32,
    pub core_version: String,
    pub build_commit: String,
    /// True once the vault runs on the FIPS 140-3 validated module.
    pub fips_active: bool,
    pub platform: String,
    /// The longest the key kept on this computer took to seal or open since the program
    /// started (0: not yet), and how long an opening waits for it, both in milliseconds. For
    /// the bug report only.
    pub slowest_key_check_ms: u32,
    pub key_check_wait_ms: u32,
}

/// The error the UI shows: a stable `code`, a Hebrew `message`, and the one next step it
/// offers (F6). Every error has a next step; none is a dead end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UiError {
    pub code: String,
    pub message: String,
    pub details: Vec<String>,
    pub action: ErrorAction,
}

/// What the button under an error does (F6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorAction {
    /// Try the same thing again, after `after_seconds` (0: now). Nothing is prepared again: a
    /// failed send keeps its approval.
    Retry { after_seconds: u32 },
    /// Fixed in Settings, in this pane (`ai`, `privacy`, `backup`, `security`, ...).
    Settings { pane: String },
    /// The parents' consent is missing: the case details, where it is recorded.
    Consent,
    /// The vault locked: open it again.
    Unlock,
    /// A fault only Or can read: the report for him.
    Report,
    /// Something of hers to change, as the message says: the button closes the message.
    Dismiss,
    /// The monthly ceiling she set is reached: raise it to `to_usd` and send the same request
    /// (its approval is kept), with no other step (round 26).
    RaiseCap { to_usd: u32 },
}

impl ErrorAction {
    #[must_use]
    pub fn retry() -> Self {
        Self::Retry { after_seconds: 0 }
    }

    #[must_use]
    pub fn settings(pane: &str) -> Self {
        Self::Settings {
            pane: pane.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AppStatus {
    pub vault_exists: bool,
    pub unlocked: bool,
    /// `on` | `off` | `unknown` (D-013: reminder only).
    pub disk_encryption: String,
    /// Set when the vault folder is inside a cloud-synced folder (the app refuses to run).
    pub cloud_synced_folder: Option<String>,
    pub fips_active: bool,
    /// No API key configured: answers come from local demo mode.
    pub demo_mode: bool,
    pub model: String,
    /// The company of `model`: `anthropic` | `openai` | `gemini` (D-040).
    pub provider: String,
    /// How the program names the AI everywhere: `Claude` | `ChatGPT` | `Gemini`.
    pub ai_name: String,
    /// Companies whose API key is saved in the vault.
    pub keys: Vec<String>,
    /// `fast` | `balanced` | `thorough`: how long the AI may think.
    pub speed: String,
    pub integrity_warning: Option<String>,
    pub lock_minutes: u32,
    /// While the vault is open: seconds until the idle lock (the UI warns in the last minute).
    pub idle_lock_in: Option<u32>,
    /// Names always hidden as the practitioner (shown in settings).
    pub practitioner: Vec<String>,
    /// Show every request on the review screen before it is sent (off by default, as Einat
    /// approved; D-062). Off: a request the gate cleared goes at once.
    pub review_always: bool,
    /// Screenshots and screen sharing show a blank window (D-037). Always on while the vault
    /// is locked; she may turn it off for the open vault in settings.
    pub screen_protection: bool,
    /// Said once after opening, when there is something to say: wrong passwords typed since
    /// the last opening (L4).
    pub since_last: Option<String>,
    /// While the vault is locked: a newer version of the program opened it, and this one does
    /// not (D-104). The version, or empty when it cannot be shown. The lock screen says to
    /// install the new version instead of asking for the password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub newer_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreatedVault {
    /// Shown once, to print. The program does not keep it.
    pub recovery_key: String,
}

/// A draft paragraph with names restored for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ParagraphView {
    pub id: String,
    pub text: String,
    pub status: DraftStatus,
    pub by_ai: bool,
    /// Human-readable sources ("S2 · דוח קודם · אבחון נוירו-התפתחותי").
    pub sources: Vec<String>,
    pub warnings: Vec<String>,
    /// Proofreading notes (D-167): a doubled word, spacing, a long sentence, absolute
    /// wording. Advice for the finish, never part of `warnings`, never a block.
    #[serde(default)]
    pub polish: Vec<String>,
    /// Everything there is to say about the paragraph, each with its kind (D-161): the
    /// `warnings`, what was found when its answer came, the verdict of the check against the
    /// sources, and the proofreading. Any kind but `polish` holds it out of "approve all".
    #[serde(default)]
    pub notes: Vec<crate::ParagraphNote>,
    /// A new wording of this approved paragraph (its id), waiting for her approval.
    pub replaces: Option<String>,
    /// Earlier wordings are kept and can be brought back (D-046).
    pub has_versions: bool,
    /// A gentle note when Claude's sentences are unlike hers ("משפטים ארוכים מהרגיל אצלך").
    pub style_note: Option<String>,
    /// How a proposed paragraph of the AI compares with her writing; `None` for her own
    /// paragraphs, approved ones, or when the profile is off.
    pub style: Option<StyleHint>,
}

/// Next to a proposed paragraph of the AI: how close it is to her writing and what to do
/// about it. All of it is worked out on her computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StyleHint {
    /// 0 to 100; `None` until enough of her writing was learned.
    pub fit: Option<u32>,
    /// What is noticeably unlike her, in words, furthest first.
    pub details: Vec<String>,
    /// What "לקרב לסגנון שלי" asks of the AI ("משפטים קצרים יותר, כ-14 מילים במשפט").
    pub ask: Option<String>,
    /// Phrases here that she usually changes, with what she writes instead.
    pub marks: Vec<StyleMark>,
}

/// A phrase she usually changes. `to` empty: she usually deletes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StyleMark {
    pub from: String,
    pub to: String,
}

/// An earlier wording of a paragraph, names restored for display (D-046).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ParagraphVersionView {
    pub id: String,
    #[ts(type = "number")]
    pub saved_at: i64,
    pub by_ai: bool,
    pub text: String,
}

/// One passage a paragraph leans on ("למה כתבת את זה?", AI-7), shown on this computer only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SourceExcerpt {
    /// Where it comes from ("שאלון קליטה · הורים", "סעיף מאושר · רקע התפתחותי").
    pub label: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SectionView {
    pub key: String,
    pub title: String,
    pub part: String,
    /// How many materials feed this section (table, sorting and Einat's choice, D-022).
    pub source_count: u32,
    /// Written from materials (not from other sections): materials can be sorted into it.
    pub sortable: bool,
    pub paragraphs: Vec<ParagraphView>,
    pub approved: bool,
    /// Who writes the first draft (D-066).
    pub mode: dv_domain::SectionMode,
    /// How to write it (round 29): hers from settings, or the template's.
    pub guide: String,
    /// `guide` is the template's text, not edited.
    pub guide_is_default: bool,
    /// `guide` is the order she writes the section in, learned from this many of her past
    /// reports (K3). 0: it is the template's text or hers.
    pub guide_learned_from: u32,
    /// The lines added for this case only.
    pub case_guide: String,
    /// The sub-headings the guide names (D-214): a paragraph line that is one of them is
    /// shown as a heading inside the section.
    #[serde(default)]
    pub subheadings: Vec<String>,
    /// What the last answer for the section said beside its paragraphs (D-161): its
    /// questions, what is missing or contradicting, the guide's lines left unanswered.
    #[serde(default)]
    pub notes: crate::SectionNotes,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatView {
    pub role: String,
    pub text: String,
    pub hidden: Vec<String>,
    pub demo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CaseDetail {
    pub id: String,
    pub meta: CaseMeta,
    pub identities: Vec<Identity>,
    pub inputs: Vec<CaseInput>,
    /// Where each material goes in the report, in the order of `inputs`.
    pub routing: Vec<MaterialRouting>,
    pub sections: Vec<SectionView>,
    /// The proposed retention date (P-07) when `meta.retention_until` is not set.
    pub retention_default: String,
    /// The made-up case to try the program on (U3).
    pub sample: bool,
    /// Sections written from materials that no material feeds yet (round 31), by title, in
    /// report order. Computed here, never by the AI.
    pub missing: Vec<String>,
    /// The materials with a record of a previous assessment, in the order "אבחונים וטיפולים
    /// קודמים" is written in (the institute first, then the community, newest first).
    pub prior_order: Vec<String>,
}

/// Where one material goes in the report (D-022).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MaterialRouting {
    pub input_id: String,
    /// Sections it feeds now, in report order.
    pub feeds: Vec<String>,
    /// Sections the sorting chose (empty when not sorted, or the text changed since).
    pub suggested: Vec<String>,
    /// Sections of the fixed table for its kind.
    pub table: Vec<String>,
    pub sorted: bool,
    /// Not read by a sorting since its text last changed: offer "מיון החומרים".
    pub needs_sorting: bool,
    /// Sorted by Claude (false: locally, in demo mode).
    pub by_ai: bool,
    /// Einat's changes.
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub passages: u32,
    /// Passages that reach at least one section.
    pub used_passages: u32,
    /// What the reading said about it (round 31), restored: plain text. Empty: not read yet.
    pub summary: String,
    /// A report by another professional: what, by whom, where, findings, recommendations.
    pub record: Option<PriorRecordView>,
    /// Numbers in the summary or the record that are not in the material ("לבדוק").
    pub summary_notes: Vec<String>,
    /// Why it goes into no request and feeds no section: a score table of an instrument she
    /// marked "לא מעבירה את זה" (D-098). `None` for every other material.
    pub left_out: Option<String>,
}

/// A previous assessment or treatment as the materials screen shows it (round 31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PriorRecordView {
    pub kind: String,
    pub by: String,
    pub setting: dv_domain::Setting,
    /// Why the child was referred to that assessment (D-209).
    pub referral: String,
    pub findings: String,
    /// Strengths and weaknesses, as that report states them (D-209).
    pub strengths: String,
    /// That report's own summary (D-209).
    pub summary: String,
    pub recommendations: String,
    /// Month and year as written in the document ("3/2024"), read here; empty when none.
    pub date: String,
}

/// What a sorting changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SortResult {
    /// Materials now sorted.
    pub sorted: u32,
    /// Materials left as they were (nothing placed, or edited meanwhile).
    pub unchanged: u32,
    /// Material-to-section links made.
    pub links: u32,
    /// Ids or sections in the answer that were not in the request (dropped).
    pub ignored: u32,
    /// Materials whose summary came back too long: not kept, offered for sorting again
    /// (D-157).
    pub too_long: u32,
    pub demo: bool,
    /// A line of the materials was left out by the last check (D-082).
    pub left_out: bool,
}

/// One piece of outgoing text as the review screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReviewPart {
    pub label: String,
    pub original: Vec<Segment>,
    pub outgoing: Vec<Segment>,
}

/// "מה יוצא מהמחשב" – everything needed to approve (or understand a block).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Prepared {
    /// Bound to the approval; `send` accepts only this exact payload.
    pub approval_id: Option<String>,
    pub parts: Vec<ReviewPart>,
    /// Always empty since the filter hides on its own (kept for older screens).
    pub suspects: Vec<Suspect>,
    /// What the filter hid on its own, for the summary card ("להחזיר" on each).
    pub auto_hidden: Vec<AutoHidden>,
    pub hidden: Vec<String>,
    pub checks: Checks,
    pub blocked: Vec<BlockReason>,
    pub demo_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SectionResult {
    pub reply: String,
    pub paragraphs: Vec<ProposedParagraph>,
    pub questions: Vec<String>,
    pub missing: Vec<String>,
    pub contradictions: Vec<String>,
    pub demo: bool,
}

/// How far an answer on its way is (D-035, D-203): the words written so far, and for a section
/// or a consultation the text itself, with the case's names put back. Shown, never kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SendProgress {
    pub words: u32,
    pub text: String,
    /// The core was busy for a moment, so `text` was not worked out: what was shown stays.
    /// Otherwise an empty `text` means nothing is to be shown (also after a lock).
    pub busy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsultResult {
    pub answer: String,
    pub demo: bool,
    /// A line of the question was left out by the last check (D-082).
    pub left_out: bool,
    /// The saved conversation this answer belongs to.
    pub conversation_id: String,
}

/// A saved conversation in the list (like the conversation list in Claude).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsultationSummary {
    pub id: String,
    pub case_id: Option<String>,
    /// "נועם · תיק-1024", shown on this computer only.
    pub case_label: Option<String>,
    /// The start of the first question.
    pub title: String,
    #[ts(type = "number")]
    pub updated_at: i64,
    pub turns: u32,
}

/// One turn of a saved conversation, as shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsultTurnView {
    /// `user` | `assistant`.
    pub role: String,
    pub text: String,
    /// What the filter hid before the question was sent.
    pub hidden: Vec<String>,
    pub demo: bool,
    #[ts(type = "number")]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsultationView {
    pub id: String,
    pub case_id: Option<String>,
    pub turns: Vec<ConsultTurnView>,
}

/// What the psychologist decided about a suspect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "decision", rename_all = "snake_case")]
#[ts(export)]
pub enum SuspectDecision {
    /// Add it to the case's identities (it will be hidden from now on).
    Hide { role: dv_domain::Role },
    /// An ordinary word that here hides a declared name ("סיפרה שאלון" = that Alon).
    IsName,
    /// An ordinary word / keep as is; remembered for this case.
    NotAName,
}

/// A name found where it will not be imported (header, footer, file properties): the
/// psychologist can add it to the case's names to hide in one click.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NameSuggestion {
    pub value: String,
    /// Where it was found ("כותרת עליונה/תחתונה", "מאפייני הקובץ · יוצר המסמך").
    pub source: String,
    pub role: Role,
}

/// The import screen: what was read, what will be hidden, and what was left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ImportPreview {
    pub file_name: String,
    /// `docx` | `odt` | `pdf` | `text` | `rtf` | `doc` | `image`
    pub format: String,
    pub pages: u32,
    pub title: String,
    pub suggested_kind: InputKind,
    /// The body as it will be stored (editable before saving).
    pub body: String,
    /// The body with what the filter would hide marked.
    pub preview: Vec<Segment>,
    /// Always empty since the filter hides on its own (kept for older screens).
    pub suspects: Vec<Suspect>,
    /// What the filter hid on its own, names from the file's properties and margins included.
    pub auto_hidden: Vec<AutoHidden>,
    pub hidden: Vec<String>,
    /// Lines that were not imported (headers, footers, page numbers).
    pub left_out: Vec<String>,
    /// Always empty: names in the margins and properties are hidden without asking.
    pub name_suggestions: Vec<NameSuggestion>,
    pub warnings: Vec<String>,
}

/// Before the Word file is made: what stops it and what the psychologist should know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExportCheck {
    /// Must be fixed first: a tag the names could not be put back into.
    pub blocking: Vec<String>,
    /// Worth completing, but the file can go out as it is: "[חסר: …]" markers stay in it,
    /// highlighted, for her to fill in (in the app or in Word).
    pub to_complete: Vec<String>,
    /// Sections without approved paragraphs (left out of the file).
    pub empty_sections: Vec<String>,
    pub included_sections: u32,
    /// Score tables entered in the case, printed as an appendix.
    pub score_tables: u32,
    /// The file name, without the child's name (file names travel in e-mails).
    pub file_name: String,
    /// Sentences the parents' version without numbers leaves out, because they hold a score
    /// (round 55, D-095): the dialog says how many.
    #[serde(default)]
    pub parents_left_out: u32,
    /// Rows of the parents' charts (0: no chart, only questionnaires or no tables).
    #[serde(default)]
    pub parents_chart_rows: u32,
    /// Proofreading notes (D-167) in the approved paragraphs that go into the file: advice,
    /// never a block.
    #[serde(default)]
    pub polish_notes: u32,
    /// What a careful colleague would look at before the file goes out (D-230): advice that
    /// points at a section, never a block.
    #[serde(default)]
    pub completeness: Vec<dv_domain::CompletenessNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReportSettings {
    pub title: String,
    pub font: String,
    pub confidentiality: String,
    pub signature: Vec<String>,
    /// The supervisor's lines (round 43), printed under her signature, as the institute's
    /// report has them for an intern. Empty: none.
    #[serde(default)]
    pub supervisor: Vec<String>,
    /// The opening sentence of the parents' version (round 55, D-095), written once.
    #[serde(default = "default_parents_opening")]
    pub parents_opening: String,
}

/// The parents' opening sentence until she writes her own.
#[must_use]
pub fn default_parents_opening() -> String {
    "להורים שלום, זהו סיכום האבחון בשפה פשוטה. הדוח המלא נשמר אצלי, ואפשר לקבל אותו בכל עת."
        .to_owned()
}

/// Her logo (round 55, D-095), as checked when she chose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LogoView {
    /// "PNG" or "JPEG".
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub size_kb: u32,
}

/// What she chose for the parents' version in the export dialog (round 55, D-095).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ParentsOptions {
    /// Scores in the chart and in the text. Off unless she turns it on, every time.
    pub show_numbers: bool,
}

/// Her Word template (EX-1), as checked when she chose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TemplateView {
    /// The report goes where `{{הדוח}}` is written; otherwise it replaces the template's body.
    pub has_marker: bool,
    pub headers: u32,
    pub footers: u32,
    pub images: u32,
    pub styles_matched: u32,
    pub styles_total: u32,
    pub size_kb: u32,
    /// How it looks (V4), for the report page in the app: what the template does not say
    /// is `None`, and the page keeps its own.
    pub font: Option<String>,
    /// Body text size, in half points (24 = 12pt).
    pub size_half_points: Option<u32>,
    pub heading_font: Option<String>,
    /// Page width and height, in twentieths of a point.
    pub page_twips: Option<[u32; 2]>,
    /// Top, right, bottom, left margins, in twentieths of a point.
    pub margins_twips: Option<[u32; 4]>,
}

/// A name typed for a case that already appears in another case (D-023).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NameMatch {
    /// What was typed.
    pub typed: String,
    pub case_id: String,
    pub case_code: String,
    pub child_name: Option<String>,
    /// Who the name is in that case.
    pub role: Role,
    pub value: String,
    /// That case is in the recycle bin.
    pub trashed: bool,
}

/// When the vault was last backed up, and whether it is time again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BackupStatus {
    #[ts(type = "number | null")]
    pub last_at: Option<i64>,
    #[ts(type = "number | null")]
    pub days_since: Option<i64>,
    /// No backup yet, the last one is older than a week, or the password changed since.
    pub due: bool,
    /// The password or the kit changed after the last backup (it opens only with the old one).
    pub secret_changed: bool,
    /// The last successful restore drill.
    #[ts(type = "number | null")]
    pub last_check_at: Option<i64>,
    /// An empty vault has nothing to lose yet: no reminder.
    pub has_cases: bool,
    /// A backup is made by itself into the folder of the last one when it is due and that
    /// folder (a removable drive) is connected.
    pub auto: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BackupDone {
    pub path: String,
    #[ts(type = "number")]
    pub bytes: u64,
    #[ts(type = "number")]
    pub created_at: i64,
}

/// A backup file that was chosen, before its password is typed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StagedBackup {
    pub file_name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    /// Whether it belongs to the open vault (`None` when no vault is open).
    pub same_vault: Option<bool>,
}

/// The result of a restore drill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BackupCheckView {
    #[ts(type = "number")]
    pub created_at: i64,
    pub cases: u32,
    pub integrity_ok: bool,
}

/// One line of the activity log, in Hebrew.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ActivityEntry {
    #[ts(type = "number")]
    pub seq: i64,
    #[ts(type = "number")]
    pub ts: i64,
    pub event: String,
    /// `access` | `send` | `case` | `security` (for the filter).
    pub kind: String,
    pub text: String,
    /// Worth a second look (a failed entry, a recovery-kit entry, an erase, an unprotected file).
    pub warn: bool,
    /// The case, named on this computer only (the log holds a keyed reference).
    pub case: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ActivityPage {
    pub entries: Vec<ActivityEntry>,
    pub more: bool,
    /// Pass back as `before` for the next page.
    #[ts(type = "number | null")]
    pub last_seq: Option<i64>,
    /// The chain of records was walked again now and is whole.
    pub intact: bool,
    #[ts(type = "number | null")]
    pub reviewed_at: Option<i64>,
}

/// A case whose retention date has passed: pointed out, never erased on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RetentionItem {
    pub case_id: String,
    /// Shown on this computer only.
    pub label: String,
    /// ISO date.
    pub until: String,
    /// The proposed default, not a date Einat chose.
    pub by_default: bool,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn sample() -> PingResponse {
        PingResponse {
            ipc_version: IPC_VERSION,
            core_version: "0.0.0".to_owned(),
            build_commit: "dev".to_owned(),
            fips_active: false,
            platform: "linux".to_owned(),
            slowest_key_check_ms: 0,
            key_check_wait_ms: 45_000,
        }
    }

    #[test]
    fn ping_crosses_the_boundary_unchanged() {
        let json = serde_json::to_string(&sample()).unwrap();
        assert_eq!(
            serde_json::from_str::<PingResponse>(&json).unwrap(),
            sample()
        );
    }

    #[test]
    fn the_json_fields_are_exactly_the_ones_the_typescript_type_declares() {
        let value = serde_json::to_value(sample()).unwrap();
        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        // The type as ts-rs generates it (in memory: the export test rewrites the file on disk
        // while the tests run, and CI already checks the checked-in copy is current).
        let ts = <PingResponse as TS>::inline(&ts_rs::Config::default());
        // Field names as declared in the type: `name: type`, outside the doc comments.
        let code: String = ts
            .split("/**")
            .map(|part| part.split_once("*/").map_or(part, |(_, rest)| rest))
            .collect();
        let body = code.split_once('{').unwrap().1.rsplit_once('}').unwrap().0;
        let mut declared: Vec<&str> = body
            .split(',')
            .filter_map(|f| f.split_once(':').map(|(name, _)| name.trim()))
            .collect();
        declared.sort_unstable();
        assert_eq!(keys, declared);
    }

    #[test]
    fn a_reply_missing_a_field_is_refused_rather_than_filled_in() {
        let mut value = serde_json::to_value(sample()).unwrap();
        value.as_object_mut().unwrap().remove("fips_active");
        assert!(serde_json::from_value::<PingResponse>(value).is_err());
    }
}
