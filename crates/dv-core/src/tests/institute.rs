//! What the institute's report asks for (round 43): the DSM-5 severity she sets goes out with
//! the DSM section in fixed words, and a paragraph with another level gets a note. Fabricated
//! data only; nothing leaves the machine.

use super::*;

#[test]
fn her_dsm_severity_goes_out_as_she_set_it_and_another_level_gets_a_note() {
    let fake = FakeTransport::default();
    let (_dir, mut core, case) = setup(Some(fake.clone()));
    // A level outside 1–3 is refused; nothing set, nothing goes out.
    assert!(core.set_dsm_severity(&case, Some(4), None).is_err());
    core.set_dsm_severity(&case, Some(2), Some(1)).unwrap();
    assert_eq!(
        core.case_detail(&case).unwrap().meta.dsm_severity,
        Some(dv_domain::DsmSeverity::new(Some(2), Some(1)))
    );
    // Editing the case details keeps it.
    let meta = core.case_detail(&case).unwrap().meta;
    core.update_case(
        &case,
        CaseMeta {
            dsm_severity: None,
            dsm_outcome: None,
            primary_axis: None,
            ..meta
        },
    )
    .unwrap();
    assert!(core.case_detail(&case).unwrap().meta.dsm_severity.is_some());

    // The DSM section is written from what she approved.
    core.add_own_paragraph(&case, "kindergarten", "אלון מגיב בעוצמה למעברים.")
        .unwrap();
    let p = core.prepare_section(&case, "dsm", "תנסח את הסעיף").unwrap();
    assert!(p.blocked.is_empty(), "{:?}", p.blocked);
    *fake.answer.lock().unwrap() = Some(api_json(&json!({
        "reply": "הנה",
        "paragraphs": [{
            "text": "[ילד] עומד בקריטריונים, ברמה 3 בתחום התקשורת החברתית.",
            "source_refs": [],
        }],
        "questions": [], "missing": [], "contradictions": [],
    })));
    core.send_section(&p.approval_id.unwrap()).unwrap();
    let sent = fake.sent.lock().unwrap().clone();
    assert!(
        sent[0].contains("תקשורת חברתית ואינטראקציה חברתית: דרגה 2"),
        "{}",
        sent[0]
    );
    assert!(sent[0].contains("מוגבלים וחוזרים: דרגה 1"));
    let dsm = core
        .case_detail(&case)
        .unwrap()
        .sections
        .into_iter()
        .find(|s| s.key == "dsm")
        .unwrap();
    assert_eq!(
        dsm.paragraphs[0].warnings,
        // The sentence is about social communication, so it is held to that domain's level.
        vec!["בפסקה כתובה דרגה 3, ואת קבעת דרגה 2. כדאי לבדוק.".to_owned()]
    );

    // Cleared: the next request says no level was set, and a level written is a note
    // (review of stage 6, R3).
    core.set_dsm_severity(&case, None, None).unwrap();
    assert!(core.case_detail(&case).unwrap().meta.dsm_severity.is_none());
    let p = core.prepare_section(&case, "dsm", "תנסח את הסעיף").unwrap();
    core.send_section(&p.approval_id.unwrap()).unwrap();
    let sent = fake.sent.lock().unwrap().clone();
    let last = sent.last().unwrap();
    assert!(
        last.contains("לא לכתוב דרגה") && !last.contains("דרגה 2"),
        "{last}"
    );
    let dsm = core
        .case_detail(&case)
        .unwrap()
        .sections
        .into_iter()
        .find(|s| s.key == "dsm")
        .unwrap();
    assert!(dsm
        .paragraphs
        .iter()
        .flat_map(|p| &p.warnings)
        .any(|w| w.contains("ועוד לא קבעת רמת חומרה")));
}

#[test]
fn the_supervisors_lines_are_printed_under_her_signature() {
    let (_dir, mut core, case) = setup(None);
    core.add_own_paragraph(&case, "referral", "ההורים של אלון פנו בשל קושי במעברים.")
        .unwrap();
    let mut settings = core.report_settings().unwrap();
    assert!(settings.supervisor.is_empty());
    settings.signature = vec!["רותם אלמוג, מתמחה בפסיכולוגיה התפתחותית".into()];
    settings.supervisor = vec![
        "בהדרכת: ד\"ר נועה בדויה".into(),
        "  ".into(),
        "פסיכולוגית התפתחותית מדריכה".into(),
    ];
    core.set_report_settings(&settings).unwrap();
    assert_eq!(core.report_settings().unwrap(), settings);

    let doc = read_docx_text(&core.export_report(&case, None).unwrap());
    let her = doc.find("מתמחה בפסיכולוגיה").unwrap();
    let supervisor = doc.find("נועה בדויה").unwrap();
    assert!(her < supervisor, "{doc}");
    assert!(doc.contains("פסיכולוגית התפתחותית מדריכה"));

    // Settings saved before round 43 have no supervisor, and still load.
    let old = r#"{"title":"דוח","font":"David","confidentiality":"חסוי","signature":["א"]}"#;
    let s: ReportSettings = serde_json::from_str(old).unwrap();
    assert!(s.supervisor.is_empty());
}

#[test]
fn the_letter_is_written_from_the_recommendations_she_did_not_unmark() {
    let fake = FakeTransport::default();
    let (_dir, mut core, case) = setup(Some(fake.clone()));
    core.add_own_paragraph(&case, "recommendations", "המלצה על ריפוי בעיסוק פעם בשבוע.")
        .unwrap();
    core.add_own_paragraph(&case, "recommendations", "המלצה על הדרכת הורים.")
        .unwrap();
    let ids: Vec<String> = core
        .case_detail(&case)
        .unwrap()
        .sections
        .into_iter()
        .find(|s| s.key == "recommendations")
        .unwrap()
        .paragraphs
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids.len(), 2);
    // Only an approved recommendation of the case can be left out.
    assert!(core
        .set_letter_left_out(&case, Some(vec!["not-a-paragraph".into()]))
        .is_err());
    core.set_letter_left_out(&case, Some(vec![ids[0].clone()]))
        .unwrap();

    let p = core.prepare_letter(&case, "school", "").unwrap();
    *fake.answer.lock().unwrap() = Some(api_json(&json!({
        "reply": "הנה",
        "paragraphs": [{ "text": "מומלצת הדרכת הורים.", "source_refs": [] }],
        "questions": [], "missing": [], "contradictions": [],
    })));
    core.send_section(&p.approval_id.unwrap()).unwrap();
    let sent = fake.sent.lock().unwrap().clone();
    assert!(sent[0].contains("הדרכת הורים"), "{}", sent[0]);
    assert!(!sent[0].contains("ריפוי בעיסוק"), "{}", sent[0]);

    // A recommendation approved after she unmarked one is in, until she unmarks it too
    // (review of stage 6, R2).
    core.add_own_paragraph(&case, "recommendations", "המלצה על טיפול רגשי.")
        .unwrap();
    let p = core.prepare_letter(&case, "school", "").unwrap();
    *fake.answer.lock().unwrap() = Some(api_json(&json!({
        "reply": "הנה",
        "paragraphs": [{ "text": "מומלץ.", "source_refs": [] }],
        "questions": [], "missing": [], "contradictions": [],
    })));
    core.send_section(&p.approval_id.unwrap()).unwrap();
    let sent = fake.sent.lock().unwrap().clone();
    let last = sent.last().unwrap();
    assert!(
        last.contains("טיפול רגשי") && !last.contains("ריפוי בעיסוק"),
        "{last}"
    );

    // Back to all of them.
    core.set_letter_left_out(&case, None).unwrap();
    let p = core.prepare_letter(&case, "school", "").unwrap();
    *fake.answer.lock().unwrap() = Some(api_json(&json!({
        "reply": "הנה",
        "paragraphs": [{ "text": "מומלץ.", "source_refs": [] }],
        "questions": [], "missing": [], "contradictions": [],
    })));
    core.send_section(&p.approval_id.unwrap()).unwrap();
    let sent = fake.sent.lock().unwrap().clone();
    assert!(sent.last().unwrap().contains("ריפוי בעיסוק"));
}

/// D-221: her decision about the criteria goes out in fixed words with the DSM section, a
/// level goes only with criteria that are met, and a paragraph that says the opposite gets
/// a note.
#[test]
fn her_dsm_outcome_is_kept_and_a_paragraph_against_it_gets_a_note() {
    let (_dir, mut core, case) = setup(None);
    assert!(core.case_detail(&case).unwrap().meta.dsm_outcome.is_none());
    core.set_dsm_outcome(&case, Some(dv_domain::DsmOutcome::NotMet))
        .unwrap();
    assert_eq!(
        core.case_detail(&case).unwrap().meta.dsm_outcome,
        Some(dv_domain::DsmOutcome::NotMet)
    );
    core.add_own_paragraph(
        &case,
        "dsm",
        "לאור כל זאת, אלון עונה על הקריטריונים להפרעה בספקטרום האוטיסטי.",
    )
    .unwrap();
    let detail = core.case_detail(&case).unwrap();
    let dsm = detail.sections.iter().find(|s| s.key == "dsm").unwrap();
    assert!(
        dsm.paragraphs[0]
            .notes
            .iter()
            .any(|n| n.kind == crate::NoteKind::DsmOutcome),
        "{:?}",
        dsm.paragraphs[0].notes
    );
    core.set_dsm_outcome(&case, Some(dv_domain::DsmOutcome::Met))
        .unwrap();
    let detail = core.case_detail(&case).unwrap();
    let dsm = detail.sections.iter().find(|s| s.key == "dsm").unwrap();
    assert!(dsm.paragraphs[0]
        .notes
        .iter()
        .all(|n| n.kind != crate::NoteKind::DsmOutcome));
    core.set_dsm_outcome(&case, None).unwrap();
    assert!(core.case_detail(&case).unwrap().meta.dsm_outcome.is_none());
}

/// D-219: a score in the summary that is not the body's gets a note, also in a paragraph she
/// wrote herself and approved; so does any other number the body does not hold.
#[test]
fn a_summary_number_that_is_not_the_bodys_gets_a_note() {
    let (_dir, mut core, case) = setup(None);
    core.add_own_paragraph(
        &case,
        "cognitive",
        "במבחן WPPSI-III המדד המילולי (VIQ) נמצא בטווח הממוצע הנמוך (83), והמדד הביצועי (PIQ) בטווח הממוצע הגבוה (111).",
    )
    .unwrap();
    core.add_own_paragraph(
        &case,
        "summary",
        "במבחן WPPSI-III המדד המילולי (VIQ) 89 והמדד הביצועי (PIQ) 111. נערכו 4 מפגשים.",
    )
    .unwrap();
    let detail = core.case_detail(&case).unwrap();
    let summary = detail.sections.iter().find(|s| s.key == "summary").unwrap();
    let lines: Vec<&str> = summary.paragraphs[0]
        .notes
        .iter()
        .filter(|n| n.kind == crate::NoteKind::SummaryNumber)
        .map(|n| n.text.as_str())
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].contains("89") && lines[0].contains("83"),
        "{lines:?}"
    );
    assert!(lines[1].contains("המספר 4"), "{lines:?}");
}

/// D-222: her ADOS choices become her own approved paragraphs of the communication section,
/// under the parts' sub-headings, with the place for her example; and the fixed sentences
/// teach the case no new name.
#[test]
fn her_ados_choices_become_her_own_paragraphs_under_their_subheadings() {
    let (_dir, mut core, case) = setup(None);
    let people_before = core.case_detail(&case).unwrap().identities.len();
    let items = core.ados_items(&case).unwrap();
    assert!(items.len() >= 10);
    // Every item at its last ending: the widest wording there is.
    let choices: Vec<dv_domain::AdosChoice> = items
        .iter()
        .map(|i| dv_domain::AdosChoice {
            item: i.key.clone(),
            option: i.options.last().unwrap().key.clone(),
        })
        .collect();
    assert_eq!(core.add_ados_paragraphs(&case, &choices).unwrap(), 3);
    let detail = core.case_detail(&case).unwrap();
    assert_eq!(detail.identities.len(), people_before);
    let section = detail
        .sections
        .iter()
        .find(|s| s.key == "communication")
        .unwrap();
    let texts: Vec<&str> = section.paragraphs.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts.len(), 3);
    assert!(texts[0].starts_with("שפה ותקשורת\n"), "{}", texts[0]);
    assert!(texts[1].starts_with("אינטראקציה חברתית הדדית\n"));
    assert!(texts[2].starts_with("משחק והתנהגויות סטריאוטיפיות\n"));
    assert!(texts.iter().all(|t| t.contains("[חסר: דוגמה מהחדר]")));
    assert!(texts[2].contains("[חסר: התחום]"));
    assert!(core.add_ados_paragraphs(&case, &[]).is_err());
    // The same choices again add nothing: no part's sentence is doubled.
    assert!(core.add_ados_paragraphs(&case, &choices).is_err());
    // One part with a new ending is added; the parts already there are not.
    let first = &items[0];
    let other = dv_domain::AdosChoice {
        item: first.key.clone(),
        option: first.options.first().unwrap().key.clone(),
    };
    assert_eq!(core.add_ados_paragraphs(&case, &[other]).unwrap(), 1);
    let detail = core.case_detail(&case).unwrap();
    let count = detail
        .sections
        .iter()
        .find(|s| s.key == "communication")
        .unwrap()
        .paragraphs
        .len();
    assert_eq!(count, 4);
}

#[test]
fn the_two_raters_of_a_questionnaire_are_compared_in_both_sheets() {
    use dv_domain::{Rater, ScoreEntry, ScoreSheet, Validity};
    let (_dir, mut core, case) = setup(None);
    let people_before = core.case_detail(&case).unwrap().identities.len();
    let sheet = |rater, inhibit: f64| ScoreSheet {
        instrument: "brief_p".into(),
        module: String::new(),
        cutoff: None,
        entries: vec![ScoreEntry {
            measure: "inhibit".into(),
            value: inhibit,
            note: String::new(),
        }],
        notes: String::new(),
        basis: None,
        rater: Some(rater),
        validity: None,
    };
    let content = |core: &mut Core, id: &str| {
        core.case_detail(&case)
            .unwrap()
            .inputs
            .into_iter()
            .find(|i| i.id == id)
            .unwrap()
    };
    let opening = dv_domain::raters::COMPARISON_OPENING;
    let parents = core
        .save_scores(&case, None, &sheet(Rater::Parent, 72.0))
        .unwrap();
    assert_eq!(parents.title, "ציוני BRIEF-P – דיווח ההורים");
    assert!(parents.content.contains("הדיווח מולא על ידי ההורים."));
    assert!(!parents.content.contains(opening));
    // The staff's sheet arrives: both texts hold the same comparison.
    let staff = core
        .save_scores(&case, None, &sheet(Rater::Teacher, 50.0))
        .unwrap();
    assert!(staff.content.contains(opening), "{}", staff.content);
    let parents_now = content(&mut core, &parents.id);
    assert!(parents_now.content.contains("צוות חינוכי 50"));
    assert!(parents_now.content.contains("פער בין הדיווחים נמצא ב"));
    // The staff's sheet is corrected and its validity scales are out of range: the parents'
    // sheet follows.
    let mut corrected = sheet(Rater::Teacher, 70.0);
    corrected.validity = Some(Validity::Doubtful);
    let staff = core
        .save_scores(&case, Some(&staff.id), &corrected)
        .unwrap();
    assert!(staff.content.contains(dv_domain::VALIDITY_DOUBTFUL));
    let parents_now = content(&mut core, &parents.id);
    assert!(parents_now.content.contains("צוות חינוכי 70"));
    assert!(parents_now.content.contains("לא נמצא פער"));
    assert!(parents_now.content.contains("ההשוואה מובאת בזהירות"));
    // Deleted: the comparison goes; put back: it returns.
    core.delete_input(&case, &staff.id).unwrap();
    assert!(!content(&mut core, &parents.id).content.contains(opening));
    core.restore_input(&case, &staff.id).unwrap();
    assert!(content(&mut core, &parents.id).content.contains(opening));
    // Fixed text only: no new name was learned from any of it.
    assert_eq!(
        core.case_detail(&case).unwrap().identities.len(),
        people_before
    );
}

/// The report's heading writes the age in words, never "5:4" (Einat, 2026-12-09).
#[test]
fn the_reports_heading_writes_the_age_in_words() {
    let (_dir, mut core, case) = setup(None);
    core.add_own_paragraph(&case, "referral", "ההורים של אלון פנו בשל קושי במעברים.")
        .unwrap();
    let doc = read_docx_text(&core.export_report(&case, None).unwrap());
    assert!(doc.contains("5 שנים ו-4 חודשים"), "{doc}");
    assert!(!doc.contains("5:4"), "{doc}");
}

/// The score tables' appendix only when she ticks it (Einat, 2026-12-09): off by default, in
/// Word and in the PDF's builder alike; the dialog still counts the tables.
#[test]
fn the_score_tables_appendix_is_printed_only_when_she_asks() {
    let (_dir, mut core, case) = setup(None);
    core.add_own_paragraph(&case, "referral", "ההורים של אלון פנו בשל קושי במעברים.")
        .unwrap();
    let sheet = dv_domain::ScoreSheet {
        instrument: "wppsi_iv".into(),
        module: String::new(),
        cutoff: None,
        entries: vec![dv_domain::ScoreEntry {
            measure: "vci".into(),
            value: 104.0,
            note: String::new(),
        }],
        notes: String::new(),
        basis: None,
        rater: None,
        validity: None,
    };
    core.save_scores(&case, None, &sheet).unwrap();
    assert_eq!(core.check_export(&case).unwrap().score_tables, 1);
    let without = read_docx_text(&core.export_report(&case, None).unwrap());
    assert!(!without.contains("נספח"), "{without}");
    let job = core
        .begin_export_report_as(&case, None, None, true)
        .unwrap();
    let (bytes, _) = core.finish_export(job.run()).unwrap();
    let with = read_docx_text(&bytes);
    assert!(
        with.contains("נספח") && with.contains("הבנה מילולית"),
        "{with}"
    );
}
