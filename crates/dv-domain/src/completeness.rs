//! Is the report whole? (D-230.) The checks a careful colleague would run before the file
//! goes out, in code on her computer: no AI, nothing sent.
//!
//! Nearly every mistake found in her past reports is one of a few kinds: a tool in the list
//! that the body never mentions, an ADOS with no module, a diagnosis with one B criterion, a
//! referral to social security with no diagnosis, "continue the treatment" with no treatment
//! in the background, a restricted interest that is never named, a recommendation in the
//! summary's prose that the list does not hold. Each is read here from the approved text and
//! from her decisions. A note is advice: it points at a section, says what to look at, and
//! never stops the file. Nothing is said about a section that has no approved text yet.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dsm::{DsmOutcome, DsmSeverity};
use crate::scores::{flat_upper, instrument_named, sheet_value, table, ScoreSheet};
use crate::synthesis::{check_primary_axis, PrimaryAxis};

/// One thing to look at before the file goes out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompletenessNote {
    /// The key of the section to open.
    pub section: String,
    pub text: String,
}

/// What the report holds and what she decided.
#[derive(Debug, Clone, Default)]
pub struct ReportFacts<'a> {
    /// The approved text of each section that has any, by section key.
    pub sections: &'a [(String, String)],
    /// The case's score sheets.
    pub sheets: &'a [ScoreSheet],
    pub outcome: Option<DsmOutcome>,
    pub severity: Option<&'a DsmSeverity>,
    pub primary: Option<PrimaryAxis>,
    /// The child's age is in the case's details.
    pub has_age: bool,
}

impl ReportFacts<'_> {
    fn text(&self, key: &str) -> &str {
        self.sections
            .iter()
            .find(|(k, _)| k == key)
            .map_or("", |(_, t)| t.as_str())
    }

    fn has(&self, key: &str) -> bool {
        !self.text(key).trim().is_empty()
    }
}

/// The sections of the assessment itself: where a tool's findings are written.
const FINDINGS: &[&str] = &[
    "cognitive",
    "communication",
    "adaptive",
    "behavior_attention",
    "emotional",
];
/// The sections that tell what was before the assessment.
const BACKGROUND: &[&str] = &[
    "referral",
    "background",
    "parents_view",
    "kindergarten",
    "prior_assessments",
];

/// The four B criteria, each by a word its heading always holds.
const B_CRITERIA: &[&[&str]] = &[
    &["סטריאוטיפי"],
    &["התעקשות על אותו", "היצמדות לא גמישה", "היצמדות לרוטינות"],
    &["תחומי עניין מוגבלים", "תחומי עניין מצומצמים"],
    &["תגובתיות"],
];
/// The words that say a criterion was not seen.
const NOT_SEEN: &[&str] = &[
    "לא נצפ",
    "לא על",
    "לא דווח",
    "אינו מתקיים",
    "לא מתקיים",
    "ללא עדות",
    "ללא ממצא",
];
const WECHSLER: &[&str] = &["wppsi_iii", "wppsi_iv", "wisc_v"];
/// What a recommendation in the summary's prose names, and how the list would name it.
const RECOMMENDED: &[(&str, &str)] = &[
    ("קלינאי", "טיפול של קלינאית תקשורת"),
    ("ריפוי בעיסוק", "ריפוי בעיסוק"),
    ("הדרכת הורים", "הדרכת הורים"),
    ("סייעת", "סייעת"),
    ("ועדת", "פנייה לוועדה"),
    ("נוירולוג", "מעקב נוירולוגי"),
    ("פסיכיאטר", "הערכה פסיכיאטרית"),
    ("פסיכודידקטי", "אבחון פסיכודידקטי"),
    ("מיומנויות חברתיות", "קבוצת מיומנויות חברתיות"),
    ("ביטוח לאומי", "פנייה לביטוח לאומי"),
];
const RECOMMENDING: &[&str] = &["מומלץ", "מומלצ", "ממליצה", "אמליץ", "יש לשקול", "יש להפנות"];
const SYNTHESIS_WORDS: &[&str] = &[
    "ראשוני",
    "משני",
    "מיסוך",
    "מסוו",
    "ממסכ",
    "ציר ראשון",
    "בבסיס הקושי",
    "אינה נובעת",
    "אינו נובע",
    "לא מתוך פרובוקציה",
];

fn sentences(text: &str) -> impl Iterator<Item = &str> {
    text.split(['.', '\n', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn names_autism(line: &str) -> bool {
    line.contains("אוטיס") || line.contains("ASD") || line.contains("F84")
}

/// The B criteria the DSM section writes as met: a heading with a finding beside it, not
/// one that says it was not seen. And how many headings it writes at all.
fn b_criteria(dsm: &str) -> (usize, usize) {
    let mut named = 0;
    let mut met = 0;
    for words in B_CRITERIA {
        let line = dsm
            .lines()
            .find(|l| words.iter().any(|w| l.contains(w)) && !l.contains("לפחות בשניים"));
        if let Some(line) = line {
            named += 1;
            // Only what is written after the heading says whether it was seen: the
            // heading itself, and a finding such as "ללא הכנה", do not.
            let finding = line.split_once(':').map_or(line, |(_, after)| after).trim();
            if !NOT_SEEN.iter().any(|w| finding.contains(w)) {
                met += 1;
            }
        }
    }
    (named, met)
}

/// Every note about the report, in the report's order.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn check_completeness(facts: &ReportFacts<'_>) -> Vec<CompletenessNote> {
    let mut out: Vec<CompletenessNote> = Vec::new();
    let mut note = |section: &str, text: String| {
        out.push(CompletenessNote {
            section: section.to_owned(),
            text,
        });
    };
    let referral = facts.text("referral");
    let cognitive = facts.text("cognitive");
    let communication = facts.text("communication");
    let dsm = facts.text("dsm");
    let summary = facts.text("summary");
    let diagnoses = facts.text("diagnoses");
    let recommendations = facts.text("recommendations");
    let body: String = FINDINGS
        .iter()
        .map(|k| facts.text(k))
        .collect::<Vec<_>>()
        .join("\n");
    let body_written = FINDINGS.iter().filter(|k| facts.has(k)).count() >= 2;

    // The age at the assessment opens the referral.
    if facts.has("referral")
        && facts.has_age
        && !["בן ", "בת ", "בגיל", "גילו", "גילה"]
            .iter()
            .any(|w| referral.contains(w))
    {
        note(
            "referral",
            "בסיבת ההפניה לא כתוב הגיל בעת האבחון.".to_owned(),
        );
    }

    // A tool with scores in the table that the body never names.
    if body_written {
        let flat = flat_upper(&body);
        for sheet in facts.sheets {
            let Some(inst) = table().iter().find(|i| i.key == sheet.instrument) else {
                continue;
            };
            // The cognitive section is about the Wechsler test, also where it does not
            // repeat its name.
            let its_section =
                WECHSLER.contains(&sheet.instrument.as_str()) && facts.has("cognitive");
            if !its_section && !instrument_named(&flat, inst) {
                note(
                    "tools",
                    format!(
                        "{} נמצא בטבלת הציונים, ואינו מוזכר בסעיפי הממצאים של הדוח.",
                        inst.name
                    ),
                );
            }
        }
    }

    // The Wechsler test: no overall score with no word about why, or a wide gap unsaid.
    if facts.has("cognitive") {
        if let Some(sheet) = facts
            .sheets
            .iter()
            .find(|s| WECHSLER.contains(&s.instrument.as_str()))
        {
            let one = std::slice::from_ref(sheet);
            let get = |m: &str| {
                sheet_value(one, &[sheet.instrument.as_str()], m)
                    .and_then(|(v, _)| v.parse::<f64>().ok())
            };
            let indexes = ["viq", "piq", "vci", "vsi", "fri", "wmi", "psi"]
                .iter()
                .filter(|m| get(m).is_some())
                .count();
            if get("fsiq").is_none() && indexes >= 2 && !cognitive.contains("לא ניתן לקבוע")
            {
                note(
                    "cognitive",
                    "בטבלה אין ציון כללי (FSIQ), ובסעיף הקוגניטיבי לא כתוב למה לא נקבע.".to_owned(),
                );
            }
            if let (Some(_), Some(v), Some(p)) = (get("fsiq"), get("viq"), get("piq")) {
                let gap = (v - p).abs();
                let said = cognitive.contains("פער") && !cognitive.contains("לא נמצא פער");
                if gap >= WIDE_GAP && !said {
                    note(
                        "cognitive",
                        format!(
                            "בין התחום המילולי ({v:.0}) לביצועי ({p:.0}) יש פער של {gap:.0} נקודות, והסעיף אינו מזכיר פער. כדאי לכתוב אם הציון הכללי מייצג."
                        ),
                    );
                }
            }
        }
    }

    // ADOS-2: the module and the result against the cut-off.
    if facts.has("communication") {
        let ados = facts.sheets.iter().find(|s| s.instrument == "ados_2");
        let named = flat_upper(communication).contains("ADOS");
        match ados {
            Some(sheet) => {
                if !communication.contains("מודול") {
                    note(
                        "communication",
                        "לא כתוב איזה מודול של ADOS-2 הועבר.".to_owned(),
                    );
                }
                let total = sheet.entries.iter().any(|e| e.measure == "total");
                if !total || sheet.cutoff.is_none() {
                    note(
                        "communication",
                        "בטבלת ה-ADOS-2 חסרים הציון הכולל או נקודת החתך, ולכן התוצאה שבדוח אינה נבדקת מולם.".to_owned(),
                    );
                }
            }
            None if named => note(
                "communication",
                "ADOS מוזכר בסעיף, והציונים שלו לא הוזנו בטבלת הציונים: המספרים שבדוח אינם נבדקים."
                    .to_owned(),
            ),
            None => {}
        }
    }

    // A restricted interest that is never named.
    for (key, text) in facts.sections {
        let unnamed = text.lines().any(|l| {
            l.split_once("אינטנסיבי וחריג")
                .is_some_and(|(before, after)| {
                    !NOT_SEEN.iter().any(|w| before.contains(w))
                        && after
                            .trim_matches(|c: char| {
                                c.is_whitespace() || matches!(c, ':' | '.' | ',')
                            })
                            .is_empty()
                })
        });
        if unnamed {
            note(
                key,
                "כתוב שיש תחומי עניין מוגבלים, ולא כתוב איזה תחום.".to_owned(),
            );
        }
    }

    // The DSM section against her decisions.
    if facts.has("dsm") {
        if facts.outcome.is_none() {
            note(
                "dsm",
                "עוד לא סימנת את ההכרעה לפי DSM-5 (עונה, אינו עונה או חשד). בלי הסימון התוכנה אינה בודקת שהסעיף והסיכום תואמים אותה.".to_owned(),
            );
        }
        if facts.outcome == Some(DsmOutcome::Met) {
            let (named, met) = b_criteria(dsm);
            if named > 0 && met < 2 {
                note(
                    "dsm",
                    format!(
                        "לאבחנה נדרשים לפחות שניים מארבעת סעיפי הדפוסים המוגבלים והחזרתיים, ובסעיף {}.",
                        match met {
                            0 => "לא כתוב אף אחד כמתקיים",
                            _ => "כתוב רק אחד כמתקיים",
                        }
                    ),
                );
            }
            if !facts.severity.is_some_and(DsmSeverity::is_set) {
                note(
                    "dsm",
                    "נקבעה אבחנה ולא נקבעה רמת חומרה. ועדות וביטוח לאומי מבקשים אותה.".to_owned(),
                );
            }
        }
    }

    // The summary: the synthesis, and what it recommends against the list.
    if facts.has("summary") {
        if facts.has("dsm") && !SYNTHESIS_WORDS.iter().any(|w| summary.contains(w)) {
            note(
                "summary",
                "בסיכום אין משפט שאומר מה ראשוני ומה משני. זה הלב של הסיכום.".to_owned(),
            );
        }
        if facts.has("recommendations") {
            let mut missing: Vec<&str> = Vec::new();
            for s in sentences(summary).filter(|s| RECOMMENDING.iter().any(|w| s.contains(w))) {
                for (word, name) in RECOMMENDED {
                    if s.contains(word)
                        && !recommendations.contains(word)
                        && !missing.contains(name)
                    {
                        missing.push(name);
                    }
                }
            }
            if !missing.is_empty() {
                note(
                    "recommendations",
                    format!(
                        "בסיכום מומלץ על מה שאינו ברשימת ההמלצות: {}.",
                        missing.join(", ")
                    ),
                );
            }
        }
    }
    if let Some(text) = check_primary_axis(facts.primary, facts.outcome) {
        note("summary", text);
    }

    // The diagnoses against the outcome.
    if facts.has("diagnoses") {
        let firm = diagnoses.lines().any(|l| {
            names_autism(l)
                && !["חשד", "נשלל", "אינ", "לא ", "ללא"]
                    .iter()
                    .any(|w| l.contains(w))
        });
        match facts.outcome {
            Some(DsmOutcome::Met) if !diagnoses.lines().any(names_autism) => note(
                "diagnoses",
                "ההכרעה היא שהקריטריונים מתקיימים, וברשימת האבחנות אין שורה של הספקטרום האוטיסטי.".to_owned(),
            ),
            Some(DsmOutcome::NotMet) if firm => note(
                "diagnoses",
                "ההכרעה היא שהקריטריונים אינם מתקיימים, וברשימת האבחנות כתובה אבחנה של הספקטרום האוטיסטי.".to_owned(),
            ),
            Some(DsmOutcome::Suspected) if firm => note(
                "diagnoses",
                "ההכרעה היא שנשאר חשד, וברשימת האבחנות האבחנה של הספקטרום האוטיסטי כתובה כקביעה.".to_owned(),
            ),
            _ => {}
        }
    }

    // The recommendations against the rest of the report.
    if facts.has("recommendations") {
        let no_diagnosis = match facts.outcome {
            Some(DsmOutcome::Met) => false,
            Some(_) => {
                !facts.has("diagnoses")
                    || !diagnoses
                        .lines()
                        .any(|l| !l.contains("חשד") && !l.trim().is_empty())
            }
            None => !facts.has("diagnoses"),
        };
        if recommendations.contains("ביטוח לאומי") && no_diagnosis {
            note(
                "recommendations",
                "בהמלצות יש פנייה לביטוח לאומי, ובדוח לא נקבעה אבחנה שמזכה בה.".to_owned(),
            );
        }
        let background: String = BACKGROUND
            .iter()
            .map(|k| facts.text(k))
            .collect::<Vec<_>>()
            .join("\n");
        let goes_on = [
            "המשך טיפול",
            "המשך הטיפול",
            "להמשיך בטיפול",
            "להמשיך את הטיפול",
        ]
        .iter()
        .any(|w| recommendations.contains(w));
        if goes_on
            && BACKGROUND.iter().any(|k| facts.has(k))
            && !["טיפול", "מטופל", "קלינאי", "ריפוי בעיסוק", "הדרכת הורים"]
                .iter()
                .any(|w| background.contains(w))
        {
            note(
                "recommendations",
                "בהמלצות כתוב על המשך טיפול, וברקע לא מתואר טיפול קיים.".to_owned(),
            );
        }
    }
    out
}

/// From this many points between the verbal and the performance side, the note asks whether
/// the overall score stands for the child. A note only: where she draws the line is hers.
pub const WIDE_GAP: f64 = 15.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scores::ScoreEntry;

    fn sections(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, t)| ((*k).to_owned(), (*t).to_owned()))
            .collect()
    }

    fn sheet(instrument: &str, cutoff: Option<f64>, entries: &[(&str, f64)]) -> ScoreSheet {
        ScoreSheet {
            instrument: instrument.to_owned(),
            module: "3".to_owned(),
            cutoff,
            entries: entries
                .iter()
                .map(|(m, v)| ScoreEntry {
                    measure: (*m).to_owned(),
                    value: *v,
                    note: String::new(),
                })
                .collect(),
            notes: String::new(),
            basis: None,
            rater: None,
            validity: None,
        }
    }

    fn texts(notes: &[CompletenessNote]) -> Vec<&str> {
        notes.iter().map(|n| n.text.as_str()).collect()
    }

    const GOOD_DSM: &str = "לאור כל זאת, הילד עונה על הקריטריונים.\n2. דפוסים מוגבלים, לפחות בשניים מהסעיפים הבאים:\n- תנועות או דיבור סטריאוטיפיים או חזרתיים: לא נצפו.\n- התעקשות על אותו דבר: מתקשה במעברים.\n- תחומי עניין מוגבלים אשר מידת העניין והעיסוק בהם אינטנסיבי וחריג: רכבות.\n- תגובתיות-יתר לקלט תחושתי: לא נצפתה.";

    #[test]
    fn a_referral_by_recommendation_and_a_finding_with_no_preparation_are_not_notes() {
        // "בהמלצת" is how the child was referred, not what the summary recommends; and
        // "ללא הכנה" is a finding, not "not seen".
        let dsm = "לאור כל זאת, הילד עונה על הקריטריונים.\n- התעקשות על אותו דבר: מתקשה במעברים ללא הכנה.\n- תחומי עניין מוגבלים אשר מידת העניין והעיסוק בהם אינטנסיבי וחריג: רכבות.";
        assert_eq!(b_criteria(dsm), (2, 2));
        let s = sections(&[
            ("dsm", dsm),
            (
                "summary",
                "הופנה לאבחון בהמלצת הנוירולוג. לקות התקשורת הראשונית עומדת בבסיס הקושי.",
            ),
            ("recommendations", "הדרכת הורים."),
        ]);
        let notes = check_completeness(&ReportFacts {
            sections: &s,
            sheets: &[],
            outcome: Some(DsmOutcome::Met),
            severity: None,
            primary: None,
            has_age: false,
        });
        assert!(
            !texts(&notes)
                .iter()
                .any(|t| t.contains("נוירולוג") || t.contains("רק אחד")),
            "{notes:?}"
        );
    }

    #[test]
    fn a_whole_report_has_nothing_to_say() {
        let s = sections(&[
            ("referral", "נועם, בן 5 שנים, הופנה לאבחון."),
            ("background", "נועם מטופל אצל קלינאית תקשורת."),
            (
                "cognitive",
                "במבחן WPPSI-III הציג תפקוד ממוצע. לא נמצא פער מובהק.",
            ),
            ("communication", "הועבר ADOS-2, מודול 3."),
            ("dsm", GOOD_DSM),
            (
                "summary",
                "לקות התקשורת הראשונית עומדת בבסיס הקושי. לאור כל זאת מומלץ על קלינאית תקשורת.",
            ),
            ("diagnoses", "הפרעה בספקטרום האוטיסטי."),
            (
                "recommendations",
                "טיפול של קלינאית תקשורת.\nהמשך טיפול.\nפנייה לביטוח לאומי.",
            ),
        ]);
        let sheets = [
            sheet(
                "wppsi_iii",
                None,
                &[("fsiq", 100.0), ("viq", 102.0), ("piq", 98.0)],
            ),
            sheet("ados_2", Some(7.0), &[("total", 11.0)]),
        ];
        let severity = DsmSeverity::new(Some(1), Some(1));
        let facts = ReportFacts {
            sections: &s,
            sheets: &sheets,
            outcome: Some(DsmOutcome::Met),
            severity: Some(&severity),
            primary: Some(PrimaryAxis::Communication),
            has_age: true,
        };
        assert_eq!(check_completeness(&facts), Vec::new());
    }

    #[test]
    fn nothing_is_said_about_a_report_not_written_yet() {
        let sheets = [sheet("ados_2", None, &[])];
        let facts = ReportFacts {
            sheets: &sheets,
            has_age: true,
            ..ReportFacts::default()
        };
        assert!(check_completeness(&facts).is_empty());
    }

    #[test]
    fn the_mistakes_of_her_past_reports_are_each_found() {
        let s = sections(&[
            ("referral", "נועם הופנה לאבחון ביוזמת הוריו."),
            ("background", "היריון ולידה תקינים."),
            ("cognitive", "במבחן WPPSI-III הציג תפקוד ממוצע."),
            ("communication", "ב-ADOS נצפה קשר עין לא עקבי. תחומי עניין מוגבלים אשר מידת העניין והעיסוק בהם אינטנסיבי וחריג."),
            ("dsm", "הילד עונה על הקריטריונים.\n- תחומי עניין מוגבלים: רכבות.\n- תגובתיות-יתר לקלט תחושתי: לא נצפתה."),
            ("summary", "נועם ילד חביב. מומלץ על ריפוי בעיסוק ועל הדרכת הורים."),
            ("diagnoses", "חשד לעיכוב שפתי."),
            ("recommendations", "הדרכת הורים.\nהמשך טיפול רגשי.\nפנייה לביטוח לאומי."),
        ]);
        let sheets = [
            sheet(
                "wppsi_iii",
                None,
                &[("fsiq", 95.0), ("viq", 110.0), ("piq", 85.0)],
            ),
            sheet("abas_2", None, &[("gac", 80.0)]),
            sheet("ados_2", None, &[("total", 11.0)]),
        ];
        let facts = ReportFacts {
            sections: &s,
            sheets: &sheets,
            outcome: Some(DsmOutcome::Met),
            severity: None,
            primary: Some(PrimaryAxis::Emotional),
            has_age: true,
        };
        let notes = check_completeness(&facts);
        let t = texts(&notes).join("\n");
        for expected in [
            "לא כתוב הגיל",
            "ABAS-II נמצא בטבלת הציונים",
            "פער של 25 נקודות",
            "איזה מודול",
            "חסרים הציון הכולל או נקודת החתך",
            "לא כתוב איזה תחום",
            "כתוב רק אחד כמתקיים",
            "לא נקבעה רמת חומרה",
            "אין משפט שאומר מה ראשוני",
            "ריפוי בעיסוק",
            "הקושי הראשוני הוא רגשי",
            "אין שורה של הספקטרום האוטיסטי",
            "לא מתואר טיפול קיים",
        ] {
            assert!(t.contains(expected), "missing: {expected}\n{t}");
        }
        // "הדרכת הורים" is in the list: only what the list lacks is named.
        assert!(!t.contains("ברשימת ההמלצות: הדרכת הורים"));
        // With the diagnosis set, social security is in place.
        assert!(!t.contains("לא נקבעה אבחנה שמזכה"));
        assert!(notes.iter().any(|n| n.section == "tools"));
    }

    #[test]
    fn a_report_that_rules_the_diagnosis_out_is_held_to_that() {
        let s = sections(&[
            ("dsm", "הילד אינו עונה על הקריטריונים."),
            (
                "diagnoses",
                "הפרעה בספקטרום האוטיסטי (ASD).\nחשד להפרעת קשב.",
            ),
            ("recommendations", "פנייה לביטוח לאומי למיצוי זכויות."),
        ]);
        let facts = ReportFacts {
            sections: &s,
            outcome: Some(DsmOutcome::NotMet),
            ..ReportFacts::default()
        };
        let t = texts(&check_completeness(&facts)).join("\n");
        assert!(
            t.contains("אינם מתקיימים, וברשימת האבחנות כתובה אבחנה"),
            "{t}"
        );
        // Only suspicions beside the line that should not be there: once it goes, no
        // diagnosis is left for social security.
        let s = sections(&[
            ("dsm", "הילד אינו עונה על הקריטריונים."),
            ("diagnoses", "חשד להפרעת קשב."),
            ("recommendations", "פנייה לביטוח לאומי למיצוי זכויות."),
        ]);
        let facts = ReportFacts {
            sections: &s,
            outcome: Some(DsmOutcome::NotMet),
            ..ReportFacts::default()
        };
        let t = texts(&check_completeness(&facts)).join("\n");
        assert!(t.contains("לא נקבעה אבחנה שמזכה"), "{t}");
        assert!(!t.contains("כתובה אבחנה"), "{t}");
    }

    #[test]
    fn no_overall_score_asks_for_the_sentence_that_says_why() {
        let sheets = [sheet("wppsi_iii", None, &[("viq", 110.0), ("piq", 85.0)])];
        let s = sections(&[("cognitive", "התחום המילולי בטווח הממוצע הגבוה.")]);
        let facts = ReportFacts {
            sections: &s,
            sheets: &sheets,
            ..ReportFacts::default()
        };
        assert!(texts(&check_completeness(&facts))[0].contains("אין ציון כללי"));
        let s = sections(&[("cognitive", "לא ניתן לקבוע ציון כללי בשל פערים מובהקים.")]);
        let facts = ReportFacts {
            sections: &s,
            sheets: &sheets,
            ..ReportFacts::default()
        };
        assert!(check_completeness(&facts).is_empty());
    }

    #[test]
    fn an_emotional_evaluation_is_not_asked_for_a_dsm_or_a_synthesis() {
        let s = sections(&[
            ("referral", "נועם, בן 6, הופנה להערכה רגשית."),
            ("emotional", "נועם ילד רגיש."),
            ("summary", "נועם ילד רגיש, הנע בין שני קטבים."),
            ("recommendations", "טיפול פסיכולוגי שבועי והדרכת הורים."),
        ]);
        let facts = ReportFacts {
            sections: &s,
            has_age: true,
            ..ReportFacts::default()
        };
        assert_eq!(check_completeness(&facts), Vec::new());
    }
}
