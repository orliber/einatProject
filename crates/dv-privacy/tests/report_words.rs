//! Her own report phrases are not names (Einat, 2026-12-09): "ילד יפה תואר" is her usual
//! opener, "להלן" opens a list. A name in a name's place stays hidden.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use dv_domain::{Identity, IdentitySource, Role};
use dv_privacy::{filter, Mark, PrivacyContext};

fn child() -> Vec<Identity> {
    vec![Identity {
        id: "c-0".to_owned(),
        case_id: "c".to_owned(),
        role: Role::Child,
        tag: "[ילד]".to_owned(),
        value: "נוגה דמיונית".to_owned(),
        aliases: Vec::new(),
        source: IdentitySource::Manual,
        reason: String::new(),
    }]
}

fn ctx(ids: &[Identity]) -> PrivacyContext<'_> {
    PrivacyContext {
        case_id: "c",
        identities: ids,
        practitioner: &[],
        allowlisted: &|_: &str| false,
        confirmed_names: &|_: &str| false,
        past_names: &|_: &str| false,
        today: (2026, 12, 9),
        masks: None,
    }
}

/// The words of `text` the filter hid.
fn hidden(text: &str) -> Vec<String> {
    let ids = child();
    let out = filter(text, &ctx(&ids)).unwrap();
    out.original_segments
        .iter()
        .filter(|s| s.mark == Some(Mark::Replaced))
        .map(|s| s.text.clone())
        .collect()
}

#[test]
fn her_report_phrases_are_not_hidden_as_names() {
    for text in [
        "נוגה ילדה יפת תואר, חייכנית וסקרנית, נראית כפי גילה.",
        "הילד יפה תואר וחייכן.",
        "ילד יפה תואר, חייכן וסקרן, נראה כפי גילו.",
        "להלן פירוט תפקודו התקשורתי.",
    ] {
        let h = hidden(text);
        assert!(h.iter().all(|w| w.contains("נוגה")), "«{text}»: hid {h:?}");
    }
}

#[test]
fn the_same_words_in_a_names_place_stay_hidden() {
    for (text, name) in [
        ("יפה אמרה שהוא מתקשה במעברים.", "יפה"),
        ("הגננת יפה סיפרה שהוא מתקשה במעברים.", "יפה"),
        ("הוא משחק עם הלן בחצר.", "הלן"),
        ("החבר מאט הגיע לבקר.", "מאט"),
    ] {
        let h = hidden(text);
        assert!(h.iter().any(|w| w.contains(name)), "«{text}»: hid {h:?}");
    }
}
