//! The severity of a DSM-5 autism spectrum diagnosis (round 43), as she sets it: one level for
//! each of the two domains. It is her decision, never the AI's: the drafting request carries
//! it as fixed words written here, and a paragraph that names another level gets a note.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Levels 1–3 for social communication and for restricted, repetitive behaviour; `None` when
/// she has not set one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DsmSeverity {
    pub social: Option<u8>,
    pub restricted: Option<u8>,
}

/// The two domains, as the report names them.
pub const SOCIAL_DOMAIN: &str = "תקשורת חברתית ואינטראקציה חברתית";
pub const RESTRICTED_DOMAIN: &str = "דפוסי התנהגות, תחומי עניין ופעילויות מוגבלים וחוזרים";

/// The DSM-5 wording of a level, in Hebrew.
#[must_use]
pub fn level_words(level: u8) -> Option<&'static str> {
    match level {
        1 => Some("נדרשת תמיכה"),
        2 => Some("נדרשת תמיכה משמעותית"),
        3 => Some("נדרשת תמיכה משמעותית מאוד"),
        _ => None,
    }
}

impl DsmSeverity {
    /// A level outside 1–3 is not kept.
    #[must_use]
    pub fn new(social: Option<u8>, restricted: Option<u8>) -> Self {
        let ok = |l: Option<u8>| l.filter(|n| level_words(*n).is_some());
        Self {
            social: ok(social),
            restricted: ok(restricted),
        }
    }

    #[must_use]
    pub fn is_set(&self) -> bool {
        self.social.is_some() || self.restricted.is_some()
    }

    fn lines(&self) -> Vec<String> {
        [
            (SOCIAL_DOMAIN, self.social),
            (RESTRICTED_DOMAIN, self.restricted),
        ]
        .into_iter()
        .filter_map(|(domain, level)| {
            let n = level?;
            Some(format!("{domain}: דרגה {n}, \"{}\"", level_words(n)?))
        })
        .collect()
    }

    /// The lines that go with the request for the DSM section: her levels, to be written as
    /// they are.
    #[must_use]
    pub fn request_text(&self) -> Option<String> {
        let lines = self.lines();
        if lines.is_empty() {
            return None;
        }
        Some(format!(
            "רמת החומרה שקבעה המאבחנת (DSM-5). לכתוב אותה בדיוק כך, בלי לשנות ובלי להוסיף רמה:\n{}",
            lines.join("\n")
        ))
    }
}

/// The fixed line for the DSM section when she has set no level: the model writes none
/// (review of stage 6, R3; the level is her decision).
pub const UNSET_REQUEST: &str =
    "רמת החומרה (DSM-5) עוד לא נקבעה בידי המאבחנת. לא לכתוב דרגה או רמת חומרה.";

/// The fixed words for the DSM section's request: her levels, or that there are none yet.
#[must_use]
pub fn severity_request(severity: Option<&DsmSeverity>) -> String {
    severity
        .and_then(DsmSeverity::request_text)
        .unwrap_or_else(|| UNSET_REQUEST.to_owned())
}

/// What she decided about the DSM-5 criteria for autism spectrum disorder (D-221). Her
/// decision, never the AI's: about a third of her reports rule the diagnosis out or stay at a
/// suspicion, and those are written in the same structure with the other ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DsmOutcome {
    /// The criteria are met.
    Met,
    /// The criteria are not met.
    NotMet,
    /// No decision yet: a suspicion that stays open.
    Suspected,
}

/// The fixed words for the DSM section's request when the criteria are met.
pub const OUTCOME_MET: &str = "ההכרעה של המאבחנת: הקריטריונים של DSM-5 להפרעה בספקטרום האוטיסטי מתקיימים. לכתוב את הסעיף כקביעה, בלי לגדר אותה ובלי לשנות אותה.";

/// The fixed words when the criteria are not met: the same structure, criterion by criterion,
/// with the finding that shows each one is not met, and a closing sentence.
pub const OUTCOME_NOT_MET: &str = "ההכרעה של המאבחנת: הקריטריונים של DSM-5 להפרעה בספקטרום האוטיסטי אינם מתקיימים. לכתוב את הסעיף באותו מבנה, קריטריון אחר קריטריון: שם הקריטריון, ואחריו הממצא מהסעיפים המאושרים שמראה שהוא אינו מתקיים (היכולת שנצפתה). קושי שנצפה נכתב יחד עם הגורם האחר שהסעיפים המאושרים מייחסים לו (קשב, שפה, חרדה, ויסות), ורק אם הייחוס כתוב שם. כשקריטריונים A ו-B אינם מתקיימים, קריטריונים C ו-D אינם רלוונטיים: לכתוב זאת במשפט אחד. הפתיח והמשפט המסיים אומרים במפורש שהקריטריונים אינם מתקיימים. כשבסעיפים המאושרים מתוארים קשיי תקשורת משניים או צורך במעקב, המשפט המסיים מזכיר אותם כפי שנכתבו שם. לא לכתוב רמת חומרה, ולא לגדר את ההכרעה.";

/// The fixed words when she leaves a suspicion open.
pub const OUTCOME_SUSPECTED: &str = "ההכרעה של המאבחנת: בשלב זה לא נקבעת אבחנה של הפרעה בספקטרום האוטיסטי, ונשאר חשד. לכתוב אילו קריטריונים נתמכים בממצאים של הסעיפים המאושרים ואילו עדיין אינם ברורים, בלשון \"חשד ל\" ולא כקביעה. המשפט המסיים אומר מה נדרש כדי להכריע (מעקב, הרחבת האבחון), רק כפי שעולה מהסעיפים המאושרים. לא לכתוב שהקריטריונים מתקיימים, ולא לכתוב רמת חומרה.";

impl DsmOutcome {
    /// The fixed words that go with the DSM section's request.
    #[must_use]
    pub fn request_text(self) -> &'static str {
        match self {
            Self::Met => OUTCOME_MET,
            Self::NotMet => OUTCOME_NOT_MET,
            Self::Suspected => OUTCOME_SUSPECTED,
        }
    }
}

/// The fixed words for the DSM section's request: her outcome when she set one, then her
/// levels. A level goes only with criteria that are met (or with no outcome set, as before
/// D-221): the other two outcomes say in their own words that none is written.
#[must_use]
pub fn dsm_request(outcome: Option<DsmOutcome>, severity: Option<&DsmSeverity>) -> String {
    match outcome {
        None => severity_request(severity),
        Some(DsmOutcome::Met) => format!("{OUTCOME_MET}\n{}", severity_request(severity)),
        Some(o) => o.request_text().to_owned(),
    }
}

/// The words that deny what follows them ("אינו עונה", "לא עומד").
const NEGATIONS: &[&str] = &[
    "אינו",
    "אינה",
    "איננו",
    "איננה",
    "אינם",
    "אינן",
    "לא",
    "ואינו",
    "ואינה",
    "ולא",
    "שאינו",
    "שאינה",
    "שלא",
];

/// What a text says about the criteria, in so many words: `Some(true)` for "עונה על
/// הקריטריונים", `Some(false)` for "אינו עונה על הקריטריונים", once for each place it says so.
fn criteria_claims(text: &str) -> Vec<bool> {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | ':' | ';' | '(' | ')' | '"'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let verb = word.trim_start_matches(['ו', 'ש']);
        if !matches!(verb, "עונה" | "עונים" | "עומד" | "עומדת" | "עומדים") {
            continue;
        }
        // "עונה על מלוא הקריטריונים", "עומד בקריטריונים", "עונה לקריטריונים".
        let about_criteria = words
            .iter()
            .skip(i + 1)
            .take(3)
            .any(|w| w.contains("קריטריונים"));
        if !about_criteria {
            continue;
        }
        let denied = i
            .checked_sub(1)
            .and_then(|j| words.get(j))
            .is_some_and(|w| NEGATIONS.contains(w))
            || i.checked_sub(2)
                .and_then(|j| words.get(j))
                .is_some_and(|w| NEGATIONS.contains(w));
        out.push(!denied);
    }
    out
}

/// A note when a paragraph says the opposite of the outcome she set (D-221): that the
/// criteria are met when she decided they are not (or left a suspicion open), or that they
/// are not met when she decided they are. Nothing while she has set no outcome.
#[must_use]
pub fn check_dsm_outcome(text: &str, outcome: Option<DsmOutcome>) -> Vec<String> {
    let Some(outcome) = outcome else {
        return Vec::new();
    };
    let claims = criteria_claims(text);
    let says_met = claims.contains(&true);
    let says_not = claims.contains(&false);
    let line = match outcome {
        DsmOutcome::Met if says_not => {
            "בפסקה כתוב שהקריטריונים אינם מתקיימים, ואת קבעת שהם מתקיימים. כדאי לבדוק."
        }
        DsmOutcome::NotMet if says_met => {
            "בפסקה כתוב שהקריטריונים מתקיימים, ואת קבעת שהם אינם מתקיימים. כדאי לבדוק."
        }
        DsmOutcome::Suspected if says_met => {
            "בפסקה כתוב שהקריטריונים מתקיימים, ואת קבעת שנשאר חשד בלי הכרעה. כדאי לבדוק."
        }
        _ => return Vec::new(),
    };
    vec![line.to_owned()]
}

/// A level written as a number or in words ("2", "שנייה", "שתיים").
fn level_of(word: &str) -> Option<u8> {
    let n = match word {
        "1" | "אחת" | "ראשונה" | "אחד" => 1,
        "2" | "שתיים" | "שנייה" | "שניה" | "שני" => 2,
        "3" | "שלוש" | "שלישית" | "שלישי" => 3,
        _ => return None,
    };
    Some(n)
}

/// The levels a text names ("דרגה 2", "רמה 3", "דרגה שנייה", "Level 1").
fn levels_in(text: &str) -> Vec<u8> {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | ':' | ';' | '(' | ')'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let word = word.trim_start_matches(['ב', 'ו', 'ה', 'ש', 'ל']);
        let construct = matches!(word, "דרגת" | "רמת");
        let named =
            construct || matches!(word, "דרגה" | "רמה") || word.eq_ignore_ascii_case("level");
        if !named {
            continue;
        }
        // "רמת חומרה 3", "דרגת התמיכה 2": the construct form is followed by its noun first.
        let mut next = words.get(i + 1);
        if construct && next.is_some_and(|w| matches!(*w, "חומרה" | "החומרה" | "תמיכה" | "התמיכה"))
        {
            next = words.get(i + 2);
        }
        if let Some(n) = next.and_then(|w| level_of(w)) {
            out.push(n);
        }
    }
    out
}

/// Which domain a sentence is about, when it names only one of them.
fn domain_of(sentence: &str) -> Option<bool> {
    let social = ["חברתי", "תקשורת"].iter().any(|w| sentence.contains(w));
    let restricted = ["מוגבל", "חוזר", "תחומי עניין", "סטריאוטיפ"]
        .iter()
        .any(|w| sentence.contains(w));
    match (social, restricted) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// A note when the DSM paragraph names a level she did not set: another level, a level of the
/// other domain in a sentence about one domain, or any level while she has set none yet
/// (review of stage 6, R3).
#[must_use]
pub fn check_dsm_severity(text: &str, severity: Option<&DsmSeverity>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(s) = severity.filter(|s| s.is_set()) else {
        for n in levels_in(text) {
            out.push(format!(
                "בפסקה כתובה דרגה {n}, ועוד לא קבעת רמת חומרה. כדאי לבדוק."
            ));
        }
        out.dedup();
        return out;
    };
    let yours = |set: &[u8]| {
        set.iter()
            .map(|l| format!("דרגה {l}"))
            .collect::<Vec<_>>()
            .join(" ו")
    };
    for sentence in text.split(['.', ';', '\n']) {
        let set: Vec<u8> = match domain_of(sentence) {
            Some(true) => s.social.into_iter().collect(),
            Some(false) => s.restricted.into_iter().collect(),
            None => [s.social, s.restricted].into_iter().flatten().collect(),
        };
        for n in levels_in(sentence) {
            if set.is_empty() {
                out.push(format!(
                    "בפסקה כתובה דרגה {n} בתחום שלא קבעת לו רמת חומרה. כדאי לבדוק."
                ));
            } else if !set.contains(&n) {
                out.push(format!(
                    "בפסקה כתובה דרגה {n}, ואת קבעת {}. כדאי לבדוק.",
                    yours(&set)
                ));
            }
        }
    }
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paragraph_against_her_outcome_gets_a_note() {
        let met = "לאור כל זאת, הילד עונה על הקריטריונים להפרעה בספקטרום האוטיסטי.";
        let not = "לסיכום, תפקודו אינו עונה לקריטריונים של ה-DSM-5 להפרעת תקשורת ראשונית.";
        assert!(check_dsm_outcome(met, None).is_empty());
        assert!(check_dsm_outcome(met, Some(DsmOutcome::Met)).is_empty());
        assert!(check_dsm_outcome(not, Some(DsmOutcome::NotMet)).is_empty());
        assert_eq!(check_dsm_outcome(met, Some(DsmOutcome::NotMet)).len(), 1);
        assert_eq!(check_dsm_outcome(met, Some(DsmOutcome::Suspected)).len(), 1);
        assert_eq!(check_dsm_outcome(not, Some(DsmOutcome::Met)).len(), 1);
        // Other wordings of the same claim, and a sentence that is about something else.
        assert_eq!(
            check_dsm_outcome("הילדה לא עומדת בקריטריונים.", Some(DsmOutcome::Met)).len(),
            1
        );
        assert_eq!(
            check_dsm_outcome("עונה על מלוא הקריטריונים.", Some(DsmOutcome::NotMet)).len(),
            1
        );
        assert!(check_dsm_outcome("עונה בקצרה כשפונים.", Some(DsmOutcome::NotMet)).is_empty());
    }

    #[test]
    fn the_request_carries_her_outcome_and_a_level_only_when_met() {
        let s = DsmSeverity::new(Some(2), Some(1));
        assert_eq!(dsm_request(None, Some(&s)), severity_request(Some(&s)));
        let met = dsm_request(Some(DsmOutcome::Met), Some(&s));
        assert!(met.starts_with(OUTCOME_MET) && met.contains("דרגה 2"));
        let not = dsm_request(Some(DsmOutcome::NotMet), Some(&s));
        assert_eq!(not, OUTCOME_NOT_MET);
        assert!(!not.contains("דרגה 2"));
        assert_eq!(
            dsm_request(Some(DsmOutcome::Suspected), None),
            OUTCOME_SUSPECTED
        );
    }

    #[test]
    fn her_levels_go_out_in_the_dsm_words_and_nothing_else() {
        let s = DsmSeverity::new(Some(2), Some(1));
        let t = s.request_text().unwrap();
        assert!(t.contains("תקשורת חברתית ואינטראקציה חברתית: דרגה 2, \"נדרשת תמיכה משמעותית\""));
        assert!(t.contains("מוגבלים וחוזרים: דרגה 1, \"נדרשת תמיכה\""));
        assert_eq!(DsmSeverity::new(Some(4), None), DsmSeverity::default());
        assert!(DsmSeverity::default().request_text().is_none());
    }

    #[test]
    fn a_paragraph_with_another_level_gets_a_note() {
        let s = DsmSeverity::new(Some(2), Some(1));
        assert!(check_dsm_severity("בתחום התקשורת החברתית: דרגה 2.", Some(&s)).is_empty());
        let notes = check_dsm_severity(
            "עומד בקריטריונים ברמה 3 (נדרשת תמיכה משמעותית מאוד).",
            Some(&s),
        );
        assert_eq!(
            notes,
            vec!["בפסקה כתובה דרגה 3, ואת קבעת דרגה 2 ודרגה 1. כדאי לבדוק.".to_owned()]
        );
        // Not set: any level written is a note (review of stage 6, R3).
        assert_eq!(
            check_dsm_severity("דרגה 3", None),
            vec!["בפסקה כתובה דרגה 3, ועוד לא קבעת רמת חומרה. כדאי לבדוק.".to_owned()]
        );
        assert!(check_dsm_severity("עומד בקריטריונים לאבחנה.", None).is_empty());
        // In words, and a level of the other domain.
        assert_eq!(
            check_dsm_severity("בתחום התקשורת החברתית: דרגה שלישית.", Some(&s)),
            vec!["בפסקה כתובה דרגה 3, ואת קבעת דרגה 2. כדאי לבדוק.".to_owned()]
        );
        assert_eq!(
            check_dsm_severity(
                "בתחום התקשורת החברתית: דרגה 1. בדפוסים המוגבלים והחוזרים: דרגה 2.",
                Some(&s)
            )
            .len(),
            2,
            "swapped levels"
        );
        assert!(check_dsm_severity(
            "בתחום התקשורת החברתית: דרגה שנייה. בדפוסים המוגבלים והחוזרים: דרגה 1.",
            Some(&s)
        )
        .is_empty());
        assert_eq!(severity_request(None), UNSET_REQUEST);
        // A number that is not a level is not one.
        assert!(check_dsm_severity("בגיל 5 נצפו 3 התנהגויות.", Some(&s)).is_empty());
        // DOMAIN-6: "רמת חומרה 3", the usual wording, is read too.
        assert_eq!(
            check_dsm_severity("האבחנה היא ברמת חומרה 3 בתחום התקשורת החברתית.", Some(&s)),
            vec!["בפסקה כתובה דרגה 3, ואת קבעת דרגה 2. כדאי לבדוק.".to_owned()]
        );
        assert_eq!(
            check_dsm_severity("דרגת התמיכה 3 בתחום התקשורת החברתית.", Some(&s)).len(),
            1
        );
        assert!(check_dsm_severity("ברמת חומרה 2 בתחום התקשורת החברתית.", Some(&s)).is_empty());
        assert_eq!(
            check_dsm_severity("רמת חומרה 2", None),
            vec!["בפסקה כתובה דרגה 2, ועוד לא קבעת רמת חומרה. כדאי לבדוק.".to_owned()]
        );
    }
}
