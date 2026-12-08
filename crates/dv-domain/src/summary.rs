//! The summary against the body of the report, in code (D-219). She builds the summary from
//! the body, and a score that is not the body's is the gravest slip there is: a summary that
//! belongs to another child. A gentle note, never a block.

use crate::scores::{find_score_mentions, fmt_value, measure_label, table, ScoreMention};

/// A score the summary gives for a test or subtest that the body gives another value for:
/// one line per measure, with what each says. A measure the body never scores gets no line
/// here (the score table has its own check).
#[must_use]
pub fn check_summary_scores(summary: &str, body: &[&str]) -> Vec<String> {
    check_summary_scores_with(summary, &body_scores(body))
}

/// The scores the body gives, read once for every paragraph of the summary.
#[must_use]
pub fn body_scores(body: &[&str]) -> Vec<ScoreMention> {
    body.iter().flat_map(|b| find_score_mentions(b)).collect()
}

/// [`check_summary_scores`], with the body's scores already read ([`body_scores`]).
#[must_use]
pub fn check_summary_scores_with(summary: &str, in_body: &[ScoreMention]) -> Vec<String> {
    let mut out = Vec::new();
    for m in find_score_mentions(summary) {
        let same: Vec<f64> = in_body
            .iter()
            .filter(|b| b.instrument == m.instrument && b.measure == m.measure)
            .map(|b| b.value)
            .collect();
        if same.is_empty() || same.iter().any(|v| (v - m.value).abs() < 1e-9) {
            continue;
        }
        let name = table()
            .iter()
            .find(|i| i.key == m.instrument)
            .and_then(|i| i.measures.iter().find(|x| x.key == m.measure))
            .map_or_else(|| m.measure.clone(), measure_label);
        let mut theirs: Vec<String> = Vec::new();
        for v in same {
            let v = fmt_value(v);
            if !theirs.contains(&v) {
                theirs.push(v);
            }
        }
        let line = format!(
            "בסיכום כתוב {name} {}, ובגוף הדוח {}",
            fmt_value(m.value),
            theirs.join(" או ")
        );
        if !out.contains(&line) {
            out.push(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "במבחן WPPSI-III המדד המילולי (VIQ) נמצא בטווח הממוצע הנמוך (83), \
והמדד הביצועי (PIQ) בטווח הממוצע הגבוה (111).";

    #[test]
    fn the_bodys_scores_in_the_summary_pass() {
        let summary = "במבחן WPPSI-III המדד המילולי (VIQ) 83 והמדד הביצועי (PIQ) 111.";
        assert!(check_summary_scores(summary, &[BODY]).is_empty());
    }

    #[test]
    fn a_summary_with_another_childs_scores_is_pointed_out() {
        // The gap the other way round: the summary of another report.
        let summary = "במבחן WPPSI-III המדד המילולי (VIQ) 89 והמדד הביצועי (PIQ) 73.";
        let notes = check_summary_scores(summary, &[BODY]);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(
            notes[0].contains("89") && notes[0].contains("83"),
            "{notes:?}"
        );
        assert!(
            notes[1].contains("73") && notes[1].contains("111"),
            "{notes:?}"
        );
    }

    #[test]
    fn a_measure_the_body_never_scores_gets_no_line() {
        let summary = "במבחן WPPSI-III מנת המשכל הכללית (FSIQ) 95.";
        assert!(check_summary_scores(summary, &[BODY]).is_empty());
        assert!(check_summary_scores(summary, &[]).is_empty());
    }
}
