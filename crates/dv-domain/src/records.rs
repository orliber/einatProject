//! Records that belong to a case. All of them are stored encrypted with the case key.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Age {
    pub years: u8,
    pub months: u8,
}

impl Age {
    /// `5:4` – the clinical notation used in reports.
    #[must_use]
    pub fn display(self) -> String {
        format!("{}:{}", self.years, self.months)
    }

    /// In words, as the report's heading writes it: "4 שנים ו-9 חודשים", "שנתיים וחודש",
    /// "5 שנים" (Einat, 2026-12-09: never "4:9" in the report).
    #[must_use]
    pub fn in_words(self) -> String {
        let years = match self.years {
            0 => String::new(),
            1 => "שנה".to_owned(),
            2 => "שנתיים".to_owned(),
            n => format!("{n} שנים"),
        };
        let months = match self.months {
            0 => String::new(),
            1 => "חודש".to_owned(),
            2 => "חודשיים".to_owned(),
            n => format!("{n} חודשים"),
        };
        match (years.is_empty(), months.is_empty()) {
            (true, true) => "0 חודשים".to_owned(),
            (false, true) => years,
            (true, false) => months,
            // "ו-" before a number, "ו" joined to a word ("שנתיים וחודש").
            (false, false) if months.starts_with(|c: char| c.is_ascii_digit()) => {
                format!("{years} ו-{months}")
            }
            (false, false) => format!("{years} ו{months}"),
        }
    }
}

#[cfg(test)]
mod age_tests {
    use super::Age;

    #[test]
    fn an_age_is_written_in_words() {
        let a = |years, months| Age { years, months }.in_words();
        assert_eq!(a(4, 9), "4 שנים ו-9 חודשים");
        assert_eq!(a(5, 0), "5 שנים");
        assert_eq!(a(2, 1), "שנתיים וחודש");
        assert_eq!(a(1, 2), "שנה וחודשיים");
        assert_eq!(a(0, 11), "11 חודשים");
        assert_eq!(a(6, 10), "6 שנים ו-10 חודשים");
    }
}

/// Parents' informed consent to AI-assisted drafting (D-008). No consent, no sending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Consent {
    /// ISO date, e.g. `2026-09-28`.
    pub given_on: String,
    pub form_version: String,
    /// Who signed, by role only (e.g. "שני ההורים").
    pub given_by: String,
}

/// Grammatical gender used for Hebrew agreement in drafts ("מתקשה" vs "מתקשה", "מגיב" vs "מגיבה").
/// Not an identifier; sent so the model writes correct Hebrew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GrammaticalGender {
    Male,
    Female,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[ts(export)]
pub struct CaseMeta {
    pub code: String,
    pub age: Option<Age>,
    pub child_gender: Option<GrammaticalGender>,
    pub current_section: Option<String>,
    /// ISO date after which the retention reminder appears.
    pub retention_until: Option<String>,
    pub consent: Option<Consent>,
    /// A follow-up assessment: the case of the assessment before (D-029).
    #[serde(default)]
    #[ts(optional)]
    pub follows: Option<String>,
    /// The report template the case was opened with (`ReportStructure::for_template`).
    /// Absent: a case from before templates were kept, in the old one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub template: Option<String>,
    /// Her addition to a section's guide for this case only (round 29), by section key. Kept
    /// with the case, so it goes when the case goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guides: Option<std::collections::BTreeMap<String, String>>,
    /// The DSM-5 severity she set (round 43), for the DSM section. Her decision, never drafted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dsm_severity: Option<crate::dsm::DsmSeverity>,
    /// What she decided about the DSM-5 criteria (D-221): met, not met, or a suspicion left
    /// open. Her decision, never drafted. Absent: not set, and the section is as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dsm_outcome: Option<crate::dsm::DsmOutcome>,
    /// The axis she decided is the primary one (D-229): what the summary's synthesis turns
    /// on. Her decision, never drafted. Absent: not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub primary_axis: Option<crate::synthesis::PrimaryAxis>,
    /// The approved recommendations she left out of the letters (round 44), by paragraph id.
    /// Every other approved one goes in, also one approved or rewritten later (D-083: all are
    /// marked until she unmarks one). Absent: all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub letter_left_out: Option<Vec<String>>,
}

/// A section of a case's report, from its template: never case data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NextSection {
    pub key: String,
    pub title: String,
}

/// One row of the case list. Names appear only locally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CaseSummary {
    pub id: String,
    pub meta: CaseMeta,
    pub child_name: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
    pub approved_sections: Vec<String>,
    /// How many sections its report has, as the report counts them (its own template, the
    /// signature aside): 15 in an older case, 16 in the institute's. Filled in by the core.
    #[serde(default)]
    pub total_sections: u32,
    /// The first section of its report, in report order, the signature aside, with no
    /// approved paragraph; `None` when all are approved. Filled in by the core.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_section: Option<NextSection>,
    /// The folder it sits in; `None` = the top level.
    pub folder_id: Option<String>,
    /// Set while the case is in the recycle bin (unix seconds).
    #[ts(type = "number | null")]
    pub deleted_at: Option<i64>,
    /// When a send for the case last failed, while none has succeeded since (unix seconds).
    #[serde(default)]
    #[ts(type = "number | null")]
    pub failed_at: Option<i64>,
}

/// A folder of cases, like in a file explorer. Folders nest to any depth. The name is sealed
/// in the vault and never leaves the computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Folder {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InputKind {
    /// Parent intake.
    Intake,
    /// A report by another professional (medical, speech therapy, OT, previous assessment).
    PriorReport,
    /// A conversation with a professional.
    Professional,
    /// Kindergarten / school: conversation or report.
    Kindergarten,
    /// Test results: score sheets, questionnaires, norm tables.
    TestScores,
    /// The psychologist's own observation during testing.
    Observation,
    /// The psychologist's notes from a session.
    SessionNote,
    FreeText,
}

impl InputKind {
    /// How the source is named to the psychologist and in `source_refs`.
    #[must_use]
    pub fn label_he(self) -> &'static str {
        match self {
            InputKind::Intake => "אינטייק הורים",
            InputKind::PriorReport => "דוח קודם",
            InputKind::TestScores => "תוצאות מבחנים",
            InputKind::Professional => "שיחה עם איש מקצוע",
            InputKind::Kindergarten => "מסגרת חינוכית",
            InputKind::Observation => "תצפית",
            InputKind::SessionNote => "תיעוד מפגש",
            InputKind::FreeText => "הערה",
        }
    }
}

impl InputKind {
    /// Guess the kind of an imported document from its first lines and file name.
    /// Only a suggestion: the psychologist confirms it on the import screen.
    #[must_use]
    pub fn guess(text: &str, file_name: &str) -> InputKind {
        let head: String = text.chars().take(800).collect();
        let hay = format!("{file_name} {head}");
        let has = |words: &[&str]| words.iter().any(|w| hay.contains(w));
        let words = head.split_whitespace().count().max(1);
        let numbers = head
            .split_whitespace()
            .filter(|w| w.chars().any(|c| c.is_ascii_digit()))
            .count();
        let score_words = has(&[
            "ציון תקן",
            "ציונים",
            "אחוזון",
            "תוצאות מבחנים",
            "טבלת ציונים",
            "WISC",
            "WPPSI",
            "Vineland",
            "ABAS",
            "Conners",
            "BRIEF",
            "ADOS",
        ]);
        let report_words = has(&[
            "דוח",
            "סיכום ביקור",
            "מכתב שחרור",
            "אבחון",
            "קלינאית",
            "ריפוי בעיסוק",
            "פיזיותרפ",
            "נוירולוג",
            "רופא",
            "ד\"ר",
            "המלצות",
        ]);
        // What the parents wrote or told (a form, a questionnaire, an e-mail from them).
        let parents = has(&[
            "אינטייק",
            "שיחת היכרות עם ההורים",
            "שאלון קליטה",
            "טופס פנייה",
            "שאלון הורים",
        ]) || (file_name.contains("הורים") && !file_name.contains("הדרכת הורים"));
        let session = has(&[
            "סיכום מפגש",
            "סיכום פגישה",
            "תיעוד מפגש",
            "מפגש מס",
            "פגישה מס",
            "רשמי מפגש",
            "מפגש 1",
            "מפגש ראשון",
        ]);
        let school = has(&[
            "גננת",
            "מחנכת",
            "יועצת בית הספר",
            "דוח גן",
            "מסגרת חינוכית",
            "סייעת",
            "מעון",
            "המטפלת במעון",
        ]);
        // Her own notes, by the file's name ("רשמי מפגשים - …"), whatever they mention.
        let notes_by_name = ["רשמי מפגש", "סיכום מפגש", "סיכומי מפגש"]
            .iter()
            .any(|w| file_name.contains(w));
        // A score sheet is mostly numbers. A report, a teacher's questionnaire, the parents'
        // form or her session notes that mention scores ("הציונים שלו עולים", "ב-WISC עבד
        // ברצינות") are what they are.
        if score_words && (numbers * 5 > words || !(report_words || parents || session || school)) {
            InputKind::TestScores
        } else if notes_by_name {
            InputKind::SessionNote
        } else if parents
            // A teacher's letter and her own notes say "בשיחה עם ההורים" too.
            || (has(&["שיחה עם ההורים"]) && !school && !session)
        {
            InputKind::Intake
        } else if session {
            InputKind::SessionNote
        } else if has(&["תצפית"]) && !report_words {
            InputKind::Observation
        } else if school && !has(&["קלינאית", "רופא", "ד\"ר"]) {
            InputKind::Kindergarten
        } else {
            // Most uploaded documents are other professionals' reports.
            InputKind::PriorReport
        }
    }
}

/// Raw material typed or uploaded by the psychologist (contains real names; never sent as is).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CaseInput {
    pub id: String,
    pub case_id: String,
    pub kind: InputKind,
    pub title: String,
    pub content: String,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ChatRole {
    User,
    Assistant,
}

/// A chat turn, stored with tags only. `hidden` lists what was hidden, by role label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatMessage {
    pub id: String,
    pub case_id: String,
    pub section_key: String,
    pub role: ChatRole,
    pub text_tagged: String,
    pub hidden: Vec<String>,
    pub demo: bool,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DraftStatus {
    Proposed,
    Approved,
    Rejected,
    Superseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Author {
    Ai,
    User,
}

/// One paragraph of a section draft, stored with tags only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DraftParagraph {
    pub id: String,
    pub case_id: String,
    pub section_key: String,
    pub position: u32,
    pub text_tagged: String,
    pub status: DraftStatus,
    pub author: Author,
    pub source_refs: Vec<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub approved_at: Option<i64>,
    /// A new wording of this approved paragraph (its id); approving it retires that one.
    #[serde(default)]
    pub replaces: Option<String>,
}

/// One numbered tag of a case's mask book and the words it hid (a number, a date, an address,
/// a place): the answer is given back with them (round 25). Kept sealed with the case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaskEntry {
    pub tag: String,
    /// The kind, as the tag names it ("תאריך").
    pub kind: String,
    pub original: String,
}

/// Exactly what left the computer for one request (tagged text), for accountability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Transmission {
    pub id: String,
    pub case_id: String,
    pub section_key: String,
    pub payload_sha256: String,
    pub model: String,
    pub payload_tagged: String,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_the_kind_of_a_document() {
        assert_eq!(
            InputKind::guess("טבלת ציונים: ציון תקן 85, אחוזון 16", "scores.pdf"),
            InputKind::TestScores
        );
        assert_eq!(
            InputKind::guess("סיכום ביקור במכון. בוצע WISC בעבר.", "a.pdf"),
            InputKind::PriorReport
        );
        assert_eq!(
            InputKind::guess("אינטייק: ההורים מתארים", "a.docx"),
            InputKind::Intake
        );
        assert_eq!(
            InputKind::guess("סיכום מפגש 3 – משחק חופשי", "a.docx"),
            InputKind::SessionNote
        );
        assert_eq!(
            InputKind::guess("שיחה עם הגננת", "a.docx"),
            InputKind::Kindergarten
        );
        assert_eq!(
            InputKind::guess("דוח ריפוי בעיסוק", "a.pdf"),
            InputKind::PriorReport
        );
        // The sample cases (tests/samples): what the parents wrote, and the nursery's report.
        assert_eq!(
            InputKind::guess("טופס פנייה לאבחון התפתחותי", "01 טופס פנייה מההורים.docx"),
            InputKind::Intake
        );
        assert_eq!(
            InputKind::guess("שלום, תודה על הפגישה.", "05 מייל מההורים אחרי הפגישה.txt"),
            InputKind::Intake
        );
        assert_eq!(
            InputKind::guess(
                "דיווח מהמעון לקראת אבחון. נפרדת מההורים בקלות.",
                "02 דיווח המטפלת במעון.odt"
            ),
            InputKind::Kindergarten
        );
        assert_eq!(
            InputKind::guess("סיכום הדרכת הורים. המלצות", "הדרכת הורים - קלינאית.pdf"),
            InputKind::PriorReport
        );
        // The real-corpus bench (fabricated): a teacher's questionnaire that mentions grades,
        // her session notes that mention the WISC or a talk with the parents, and a school
        // counsellor's referral that mentions one.
        assert_eq!(
            InputKind::guess(
                "שאלון למחנכת. בקריאה הוא איטי. בהקראה של המבחן הציונים שלו עולים.",
                "שאלון מחנכת.docx"
            ),
            InputKind::Kindergarten
        );
        assert_eq!(
            InputKind::guess(
                "מפגש 1: הגיע עם אביו. ב-WISC עבד ברצינות, בצפנים עבד לאט.",
                "רשמי מפגשים - א.txt"
            ),
            InputKind::SessionNote
        );
        assert_eq!(
            InputKind::guess(
                "מפגש 1: נפרדה בקלות. מפגש 3: שיחה עם ההורים על השינה.",
                "רשמי מפגשים - ש.txt"
            ),
            InputKind::SessionNote
        );
        assert_eq!(
            InputKind::guess(
                "שירות ייעוץ. הוא לומד אצל המחנכת. בשיחה עם ההורים הם סיפרו על קושי דומה.",
                "IMG_0001.jpg"
            ),
            InputKind::Kindergarten
        );
        assert_eq!(
            InputKind::guess("שאלון הורים. הציונים שלו בבית הספר ירדו השנה.", "a.docx"),
            InputKind::Intake
        );
    }
}
