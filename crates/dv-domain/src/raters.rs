//! Two reports on one questionnaire (D-224): the parents' and the educational setting's,
//! compared by a fixed rule. No interpretation: which of the two is closer to the child is
//! hers to say, the sheet only shows where they part.

use crate::compare::notable;
use crate::scores::{classify, fmt_value, measure_label, table, Rater, ScoreSheet, Validity};

/// How the comparison opens. Also how its lines are known in a sheet's text.
pub const COMPARISON_OPENING: &str = "השוואה בין דיווח ההורים לדיווח הצוות החינוכי באותו כלי:";
/// What a gap between raters is, said once under the rows.
pub const COMPARISON_NOTE: &str = "פער בין מדווחים מתואר בדוח כממצא (התנהגות שונה בבית ובמסגרת, או נקודות מבט שונות), ואינו קובע מי מהם מדויק יותר.";

/// The sheet among `others` that is the same questionnaire (and module) from the other rater.
#[must_use]
pub fn counterpart<'a>(sheet: &ScoreSheet, others: &'a [ScoreSheet]) -> Option<&'a ScoreSheet> {
    let rater = sheet.rater?;
    others.iter().find(|o| {
        o.instrument == sheet.instrument
            && o.module.trim() == sheet.module.trim()
            && o.rater.is_some_and(|r| r != rater)
    })
}

/// The comparison lines for a sheet's text, or `None` when the two are not the two raters'
/// reports on one questionnaire or share no measure. Parents first, whichever sheet asks.
///
/// A row is a gap when the two values are at least a standard deviation apart on the scale
/// (the size [`notable`] uses for a follow-up) and, where the measure has ranges, fall in
/// different ranges.
#[must_use]
pub fn comparison(sheet: &ScoreSheet, other: &ScoreSheet) -> Option<String> {
    let (a, b) = (sheet.rater?, other.rater?);
    if a == b || sheet.instrument != other.instrument || sheet.module.trim() != other.module.trim()
    {
        return None;
    }
    let inst = table().iter().find(|i| i.key == sheet.instrument)?;
    if !inst.raters {
        return None;
    }
    let (parent, teacher) = if a == Rater::Parent {
        (sheet, other)
    } else {
        (other, sheet)
    };
    let mut out = String::new();
    let (mut gaps, mut rows) = (Vec::new(), 0);
    for p in &parent.entries {
        let Some(t) = teacher.entries.iter().find(|t| t.measure == p.measure) else {
            continue;
        };
        let Some(measure) = inst.measures.iter().find(|m| m.key == p.measure) else {
            continue;
        };
        let band = |v: f64| classify(measure, v).map(|b| b.label.as_str());
        let (pb, tb) = (band(p.value), band(t.value));
        let apart = notable(measure.scale, p.value - t.value) && (pb != tb || pb.is_none());
        let side = |v: f64, b: Option<&str>| match b {
            Some(b) => format!("{} ({b})", fmt_value(v)),
            None => fmt_value(v),
        };
        let label = measure_label(measure);
        out.push_str(&format!(
            "{label}: הורים {}, צוות חינוכי {} – {}\n",
            side(p.value, pb),
            side(t.value, tb),
            if apart {
                "פער בין הדיווחים"
            } else {
                "דיווחים דומים"
            }
        ));
        rows += 1;
        if apart {
            gaps.push(label);
        }
    }
    if rows == 0 {
        return None;
    }
    let mut text = format!("{COMPARISON_OPENING}\n{out}");
    if gaps.is_empty() {
        text.push_str("לא נמצא פער בין שני הדיווחים במדדים שהוזנו בשניהם.\n");
    } else {
        text.push_str(&format!("פער בין הדיווחים נמצא ב: {}.\n", gaps.join("; ")));
        text.push_str(COMPARISON_NOTE);
        text.push('\n');
    }
    if other.validity == Some(Validity::Doubtful) && inst.validity_scales {
        text.push_str(&format!(
            "בדיווח של {} מדדי התקפות חורגים מהטווח המקובל, ולכן ההשוואה מובאת בזהירות.\n",
            other.rater.map_or("", Rater::label)
        ));
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scores::{format_sheet_beside, format_sheet_with, ScoreEntry, SheetHabits};

    fn sheet(rater: Option<Rater>, values: &[(&str, f64)]) -> ScoreSheet {
        ScoreSheet {
            instrument: "brief_p".into(),
            module: String::new(),
            cutoff: None,
            entries: values
                .iter()
                .map(|(k, v)| ScoreEntry {
                    measure: (*k).into(),
                    value: *v,
                    note: String::new(),
                })
                .collect(),
            notes: String::new(),
            basis: None,
            rater,
            validity: None,
        }
    }

    #[test]
    fn a_gap_needs_a_standard_deviation_and_another_range() {
        let parents = sheet(
            Some(Rater::Parent),
            &[("inhibit", 72.0), ("shift", 58.0), ("gec", 66.0)],
        );
        let staff = sheet(
            Some(Rater::Teacher),
            &[("inhibit", 55.0), ("shift", 52.0), ("working_memory", 70.0)],
        );
        let text = comparison(&parents, &staff).unwrap();
        assert!(text.starts_with(COMPARISON_OPENING));
        assert!(text.contains("הורים 72"), "{text}");
        assert!(text.contains("צוות חינוכי 55"), "{text}");
        // Six points apart and the same range: not a gap. A measure in one sheet only: no row.
        assert_eq!(text.matches("פער בין הדיווחים\n").count(), 1, "{text}");
        assert_eq!(text.matches("דיווחים דומים").count(), 1, "{text}");
        assert!(!text.contains("GEC") && !text.contains("WM"), "{text}");
        assert!(text.contains(COMPARISON_NOTE));
        // The same rows whichever sheet asks, parents first.
        assert_eq!(comparison(&staff, &parents).unwrap(), text);
    }

    #[test]
    fn only_the_two_raters_of_one_questionnaire_are_compared() {
        let parents = sheet(Some(Rater::Parent), &[("inhibit", 72.0)]);
        let again = sheet(Some(Rater::Parent), &[("inhibit", 50.0)]);
        let unsaid = sheet(None, &[("inhibit", 50.0)]);
        let mut srs = sheet(Some(Rater::Teacher), &[("total", 70.0)]);
        srs.instrument = "srs_2".into();
        assert_eq!(comparison(&parents, &again), None);
        assert_eq!(comparison(&parents, &unsaid), None);
        assert_eq!(comparison(&parents, &srs), None);
        let others = [
            again,
            unsaid,
            srs,
            sheet(Some(Rater::Teacher), &[("inhibit", 50.0)]),
        ];
        assert_eq!(counterpart(&parents, &others), Some(&others[3]));
        assert_eq!(counterpart(&others[1], &others), None);
        // Not a questionnaire of two raters: the field says nothing and compares nothing.
        let mut wppsi = sheet(Some(Rater::Parent), &[("fsiq", 100.0)]);
        wppsi.instrument = "wppsi_iv".into();
        let mut other = wppsi.clone();
        other.rater = Some(Rater::Teacher);
        assert_eq!(comparison(&wppsi, &other), None);
        assert!(!format_sheet_with(&wppsi, SheetHabits::default())
            .unwrap()
            .contains("מולא על ידי"));
    }

    #[test]
    fn the_sheet_says_who_filled_it_and_what_the_validity_scales_say() {
        let mut parents = sheet(Some(Rater::Parent), &[("inhibit", 72.0)]);
        let plain = format_sheet_with(&parents, SheetHabits::default()).unwrap();
        assert!(plain.contains("הדיווח מולא על ידי ההורים."), "{plain}");
        assert!(!plain.contains("מדדי התקפות"), "{plain}");
        parents.validity = Some(Validity::Doubtful);
        let text = format_sheet_with(&parents, SheetHabits::default()).unwrap();
        assert!(text.contains(crate::scores::VALIDITY_DOUBTFUL), "{text}");
        parents.validity = Some(Validity::Valid);
        let text = format_sheet_with(&parents, SheetHabits::default()).unwrap();
        assert!(text.contains(crate::scores::VALIDITY_OK), "{text}");
        // A doubtful report on the other side is said in the comparison too.
        let mut staff = sheet(Some(Rater::Teacher), &[("inhibit", 50.0)]);
        staff.validity = Some(Validity::Doubtful);
        let text = format_sheet_beside(&parents, SheetHabits::default(), Some(&staff)).unwrap();
        assert!(
            text.contains("בדיווח של הצוות החינוכי מדדי התקפות חורגים"),
            "{text}"
        );
        // An instrument without validity scales never carries the line.
        let mut srs = sheet(Some(Rater::Parent), &[("total", 70.0)]);
        srs.instrument = "srs_2".into();
        srs.validity = Some(Validity::Doubtful);
        let text = format_sheet_with(&srs, SheetHabits::default()).unwrap();
        assert!(!text.contains("מדדי התקפות"), "{text}");
    }

    #[test]
    fn a_sheet_saved_before_reads_without_the_new_fields() {
        let old = r#"{"instrument":"brief_p","module":"","cutoff":null,"entries":[],"notes":""}"#;
        let sheet: ScoreSheet = serde_json::from_str(old).unwrap();
        assert_eq!((sheet.rater, sheet.validity), (None, None));
        assert!(!serde_json::to_string(&sheet).unwrap().contains("rater"));
    }
}
