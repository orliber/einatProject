//! What is primary and what is secondary (D-229): the sentence her summary turns on.
//!
//! Her report is an argument, not a list of findings. A child is rarely referred "only" for
//! the question of autism: the referral is about behaviour, emotion or language, and the
//! report says which difficulty is the primary one and which follow from it. That is her
//! decision, never the AI's: the summary and the recommendations are asked for with it as
//! fixed words written here, and a report that says otherwise elsewhere gets a note.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::dsm::DsmOutcome;

/// The axis she decided is the primary one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PrimaryAxis {
    /// Social communication is primary; behaviour and emotion follow from it or mask it.
    Communication,
    /// The emotional state (anxiety, distress) is primary; the communication signs follow.
    Emotional,
    /// Language is primary; the pragmatic difficulty follows from the language gap.
    Language,
    /// Attention and regulation are primary.
    Attention,
}

impl PrimaryAxis {
    /// As the screens name it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Communication => "התקשורת",
            Self::Emotional => "המצב הרגשי",
            Self::Language => "השפה",
            Self::Attention => "הקשב והוויסות",
        }
    }

    /// The fixed words that go with the request for the summary and the recommendations.
    #[must_use]
    pub fn request_text(self) -> &'static str {
        match self {
            Self::Communication => PRIMARY_COMMUNICATION,
            Self::Emotional => PRIMARY_EMOTIONAL,
            Self::Language => PRIMARY_LANGUAGE,
            Self::Attention => PRIMARY_ATTENTION,
        }
    }
}

/// Communication is primary.
pub const PRIMARY_COMMUNICATION: &str = "ההכרעה של המאבחנת על הסינתזה: הקושי הראשוני הוא בתקשורת החברתית, וקשיי ההתנהגות והרגש משניים לו או ממסכים אותו. לכתוב את משפט הסינתזה לפי ההכרעה הזאת, רק מתוך מה שכתוב בסעיפים המאושרים, בלי להפוך אותה ובלי להוסיף גורם שלא נכתב שם. ההמלצות נגזרות ממנה: קודם המענה לקושי הראשוני.";
/// The emotional state is primary.
pub const PRIMARY_EMOTIONAL: &str = "ההכרעה של המאבחנת על הסינתזה: הקושי הראשוני הוא רגשי, וקשיי תקשורת, ככל שתוארו בסעיפים, משניים לו. לכתוב את משפט הסינתזה לפי ההכרעה הזאת, רק מתוך מה שכתוב בסעיפים המאושרים, בלי להפוך אותה ובלי להוסיף גורם שלא נכתב שם. ההמלצות נגזרות ממנה: קודם המענה לקושי הראשוני.";
/// Language is primary.
pub const PRIMARY_LANGUAGE: &str = "ההכרעה של המאבחנת על הסינתזה: הקושי הראשוני הוא שפתי, וקשיי תקשורת, ככל שתוארו בסעיפים, משניים לפער השפתי. לכתוב את משפט הסינתזה לפי ההכרעה הזאת, רק מתוך מה שכתוב בסעיפים המאושרים, בלי להפוך אותה ובלי להוסיף גורם שלא נכתב שם. ההמלצות נגזרות ממנה: קודם המענה לקושי הראשוני.";
/// Attention is primary.
pub const PRIMARY_ATTENTION: &str = "ההכרעה של המאבחנת על הסינתזה: הקושי הראשוני הוא בקשב ובוויסות, וקשיי תקשורת, ככל שתוארו בסעיפים, משניים לו. לכתוב את משפט הסינתזה לפי ההכרעה הזאת, רק מתוך מה שכתוב בסעיפים המאושרים, בלי להפוך אותה ובלי להוסיף גורם שלא נכתב שם. ההמלצות נגזרות ממנה: קודם המענה לקושי הראשוני.";

/// Every fixed request text of this module, for the tests that read all fixed text.
pub const PRIMARY_TEXTS: [&str; 4] = [
    PRIMARY_COMMUNICATION,
    PRIMARY_EMOTIONAL,
    PRIMARY_LANGUAGE,
    PRIMARY_ATTENTION,
];

/// A note when her two decisions do not sit together: the criteria are met and the primary
/// axis is not communication, or the criteria are not met and it is. Nothing while either is
/// not set, or while a suspicion is left open.
#[must_use]
pub fn check_primary_axis(
    primary: Option<PrimaryAxis>,
    outcome: Option<DsmOutcome>,
) -> Option<String> {
    match (primary?, outcome?) {
        (PrimaryAxis::Communication, DsmOutcome::NotMet) => Some(
            "קבעת שהקושי הראשוני הוא בתקשורת, וההכרעה לפי DSM-5 היא שהקריטריונים אינם מתקיימים. כדאי לבדוק ששתי ההכרעות מתיישבות.".to_owned(),
        ),
        (p, DsmOutcome::Met) if p != PrimaryAxis::Communication => Some(format!(
            "קבעת שהקושי הראשוני הוא {}, וההכרעה לפי DSM-5 היא שהקריטריונים מתקיימים. כדאי לבדוק ששתי ההכרעות מתיישבות.",
            match p {
                PrimaryAxis::Emotional => "רגשי",
                PrimaryAxis::Language => "שפתי",
                _ => "בקשב ובוויסות",
            }
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: &str = "לכתוב את משפט הסינתזה לפי ההכרעה הזאת, רק מתוך מה שכתוב בסעיפים המאושרים, בלי להפוך אותה ובלי להוסיף גורם שלא נכתב שם. ההמלצות נגזרות ממנה: קודם המענה לקושי הראשוני.";

    #[test]
    fn every_axis_has_its_fixed_words_with_the_same_frame() {
        for t in PRIMARY_TEXTS {
            assert!(t.starts_with("ההכרעה של המאבחנת על הסינתזה:"));
            assert!(t.ends_with(FRAME), "{t}");
        }
        assert_eq!(PrimaryAxis::Emotional.request_text(), PRIMARY_EMOTIONAL);
    }

    #[test]
    fn the_two_decisions_are_held_against_each_other() {
        use DsmOutcome::{Met, NotMet, Suspected};
        use PrimaryAxis::{Communication, Emotional, Language};
        assert!(check_primary_axis(Some(Communication), Some(Met)).is_none());
        assert!(check_primary_axis(Some(Emotional), Some(NotMet)).is_none());
        assert!(check_primary_axis(Some(Communication), Some(NotMet)).is_some());
        assert!(check_primary_axis(Some(Language), Some(Met))
            .unwrap()
            .contains("שפתי"));
        assert!(check_primary_axis(Some(Emotional), Some(Suspected)).is_none());
        assert!(check_primary_axis(None, Some(Met)).is_none());
        assert!(check_primary_axis(Some(Emotional), None).is_none());
    }
}
