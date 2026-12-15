//! Her bank of wording (D-227), the emotional evaluation (D-228), what is primary (D-229) and
//! the check of the whole report (D-230). Fabricated data only; nothing leaves the machine.

use super::*;
use dv_domain::{BankChoice, ScoreEntry, ScoreSheet};

fn choice(group: &str, item: &str, option: &str) -> BankChoice {
    BankChoice {
        group: group.to_owned(),
        item: item.to_owned(),
        option: option.to_owned(),
    }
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

fn texts(core: &mut Core, case: &str, key: &str) -> Vec<String> {
    core.case_detail(case)
        .unwrap()
        .sections
        .into_iter()
        .find(|s| s.key == key)
        .unwrap()
        .paragraphs
        .into_iter()
        .map(|p| p.text)
        .collect()
}

/// The sentences are written with the child's name, age and gender and with the scores of
/// the case's sheets; they are her own approved paragraphs, teach the case no new name, and
/// the score check has nothing to say about them.
#[test]
fn her_choices_become_her_own_paragraphs_with_the_cases_name_and_scores() {
    let (_dir, mut core, case) = setup(None);
    let people_before = core.case_detail(&case).unwrap().identities.len();
    core.save_scores(
        &case,
        None,
        &sheet(
            "wppsi_iii",
            None,
            &[
                ("viq", 112.0),
                ("piq", 88.0),
                ("information", 13.0),
                ("block_design", 6.0),
            ],
        ),
    )
    .unwrap();
    core.save_scores(&case, None, &sheet("ados_2", Some(7.0), &[("total", 11.0)]))
        .unwrap();
    let bank = core.phrase_bank(&case).unwrap();
    assert!(bank.iter().any(|g| g.key == "tasks_verbal"));
    // The institute's report has no family observation: its group is not offered.
    assert!(!bank.iter().any(|g| g.section == "family_observation"));

    assert_eq!(
        core.add_bank_paragraphs(
            &case,
            "referral",
            &[choice("referral_opening", "who_referred", "parents")]
        )
        .unwrap(),
        1
    );
    let referral = texts(&mut core, &case, "referral");
    assert!(
        referral[0].starts_with("אלון, בן 5 שנים ו-4 חודשים בעת האבחון, הופנה לאבחון"),
        "{}",
        referral[0]
    );
    assert_eq!(
        core.add_bank_paragraphs(
            &case,
            "cognitive",
            &[
                choice("tasks_verbal", "information", "add"),
                choice("tasks_performance", "block_design", "add"),
                choice("score_meaning", "overall", "gap"),
            ]
        )
        .unwrap(),
        3
    );
    core.add_bank_paragraphs(
        &case,
        "communication",
        &[choice("ados_result", "result", "positive_number")],
    )
    .unwrap();
    let detail = core.case_detail(&case).unwrap();
    assert_eq!(detail.identities.len(), people_before);
    for key in ["cognitive", "communication"] {
        let section = detail.sections.iter().find(|s| s.key == key).unwrap();
        for p in &section.paragraphs {
            assert_eq!(p.status, DraftStatus::Approved);
            assert!(!p.by_ai);
            let held: Vec<_> = p
                .notes
                .iter()
                .filter(|n| n.kind != crate::NoteKind::Polish)
                .collect();
            assert!(held.is_empty(), "{key}: {} -> {held:?}", p.text);
        }
    }
    let cognitive = texts(&mut core, &case, "cognitive");
    assert!(cognitive[0].contains("הציג אלון תפקוד ממוצע גבוה (מידע 13)"));
    assert!(cognitive[2].contains("(VIQ 112)") && cognitive[2].contains("(PIQ 88)"));
    // The same choice again adds nothing; an unknown one, or one of another section, is refused.
    assert!(core
        .add_bank_paragraphs(
            &case,
            "referral",
            &[choice("referral_opening", "who_referred", "parents")]
        )
        .is_err());
    assert!(core
        .add_bank_paragraphs(&case, "referral", &[choice("dsm_a", "reciprocity", "met")])
        .is_err());
    assert!(core.add_bank_paragraphs(&case, "signature", &[]).is_err());
}

/// Every sentence of the bank, in both genders, passes the filter as it is: no word of her
/// fixed wording is taken for a name and hidden.
#[test]
fn no_word_of_the_bank_is_taken_for_a_name() {
    let (_dir, mut core, case) = setup(None);
    let mut taken = Vec::new();
    for text in dv_domain::bank_fixed_texts() {
        // The place of the child's name: the name of the case's child.
        let text = text.replace('\u{1}', "אלון");
        let outcome = core.preview_filter(&case, &text).unwrap();
        // The child's own name is hidden, as it must be; nothing else is.
        // The diagnosis code reads as an identifying number and is masked on the way out
        // (fail-closed); in the report it is written as it is (checked below).
        let fine = |h: &String| h == "שם הילד/ה" || h == "מספר מזהה";
        if !(outcome.auto_hidden.is_empty() && outcome.hidden.iter().all(fine)) {
            taken.push(format!(
                "{text}: {:?} {:?}",
                outcome.auto_hidden, outcome.hidden
            ));
        }
    }
    assert!(taken.is_empty(), "{}", taken.join("\n"));
    core.add_bank_paragraphs(&case, "diagnoses", &[choice("diagnoses", "asd", "add")])
        .unwrap();
    assert_eq!(
        texts(&mut core, &case, "diagnoses"),
        ["הפרעה בספקטרום האוטיסטי (Autism Spectrum Disorder; 299.00 F84.0)."]
    );
    let check = core.check_export(&case).unwrap();
    assert!(check.blocking.is_empty(), "{:?}", check.blocking);
    assert!(check.to_complete.is_empty(), "{:?}", check.to_complete);
}

/// D-228: an emotional evaluation is a report of its own: no tools, scores, DSM or list of
/// diagnoses; a family observation; and the bank offers only what such a report holds.
#[test]
fn an_emotional_evaluation_is_a_report_of_its_own() {
    let (_dir, mut core, _case) = setup(None);
    let case = core
        .create_case(
            CaseMeta {
                code: "TEST-0020".into(),
                child_gender: Some(GrammaticalGender::Female),
                consent: Some(consent()),
                template: Some(dv_domain::EMOTIONAL_TEMPLATE.to_owned()),
                ..CaseMeta::default()
            },
            vec![IdentityInput {
                id: None,
                role: Role::Child,
                value: "נטע".into(),
                aliases: vec![],
            }],
        )
        .unwrap();
    let detail = core.case_detail(&case).unwrap();
    assert_eq!(
        detail.meta.template.as_deref(),
        Some(dv_domain::EMOTIONAL_TEMPLATE)
    );
    let keys: Vec<&str> = detail.sections.iter().map(|s| s.key.as_str()).collect();
    for absent in [
        "tools",
        "cognitive",
        "communication",
        "adaptive",
        "dsm",
        "diagnoses",
    ] {
        assert!(!keys.contains(&absent), "{absent}");
    }
    let at = |k: &str| keys.iter().position(|x| *x == k).unwrap();
    assert!(at("appearance") < at("family_observation"));
    assert!(at("family_observation") < at("emotional"));
    assert!(at("emotional") < at("summary"));
    // The template stays with the case.
    core.update_case(
        &case,
        CaseMeta {
            template: None,
            ..detail.meta.clone()
        },
    )
    .unwrap();
    assert_eq!(
        core.case_detail(&case).unwrap().meta.template.as_deref(),
        Some(dv_domain::EMOTIONAL_TEMPLATE)
    );
    let bank = core.phrase_bank(&case).unwrap();
    assert!(bank.iter().all(|g| keys.contains(&g.section.as_str())));
    assert!(!bank.iter().any(|g| g.section == "dsm"));
    assert_eq!(
        core.add_bank_paragraphs(
            &case,
            "family_observation",
            &[
                choice("dyads", "mother", "add"),
                choice("dyads", "together", "add")
            ]
        )
        .unwrap(),
        2
    );
    let family = texts(&mut core, &case, "family_observation");
    assert!(family[0].starts_with("אם וילדה:"), "{}", family[0]);
    core.add_bank_paragraphs(
        &case,
        "emotional",
        &[
            choice("emotional_frame", "poles", "contact"),
            choice("emotional_frame", "parents", "close"),
        ],
    )
    .unwrap();
    let emotional = texts(&mut core, &case, "emotional");
    assert!(emotional[0].starts_with("היא נעה בין דפוס קשר מתנגד"));
    assert!(emotional[0].contains("קיים קשר קרוב בין נטע להוריה, היא מרגישה בטוחה בנוכחותם."));
    // The file is made, with the family observation in it, and nothing asks for a DSM.
    let check = core.check_export(&case).unwrap();
    assert!(check.blocking.is_empty(), "{:?}", check.blocking);
    assert_eq!(check.included_sections, 2);
    assert!(check.completeness.is_empty(), "{:?}", check.completeness);
    // The guide of the family observation can be edited like any section's.
    core.set_section_guide("family_observation", "מה נצפה.")
        .unwrap();
}

/// D-229: what is primary is hers, is kept with the case, goes out in fixed words with the
/// summary, and is held against the DSM outcome.
#[test]
fn what_is_primary_is_kept_goes_out_with_the_summary_and_is_checked() {
    let fake = FakeTransport::default();
    let (_dir, mut core, case) = setup(Some(fake.clone()));
    assert!(core.case_detail(&case).unwrap().meta.primary_axis.is_none());
    core.set_primary_axis(&case, Some(dv_domain::PrimaryAxis::Emotional))
        .unwrap();
    let meta = core.case_detail(&case).unwrap().meta;
    assert_eq!(meta.primary_axis, Some(dv_domain::PrimaryAxis::Emotional));
    // Editing the details keeps it.
    core.update_case(
        &case,
        CaseMeta {
            primary_axis: None,
            ..meta
        },
    )
    .unwrap();
    assert!(core.case_detail(&case).unwrap().meta.primary_axis.is_some());

    core.add_own_paragraph(&case, "emotional", "אלון נע בין נינוחות לבין דריכות.")
        .unwrap();
    let p = core.prepare_section(&case, "summary", "").unwrap();
    assert!(p.blocked.is_empty(), "{:?}", p.blocked);
    core.send_section(&p.approval_id.unwrap()).unwrap();
    let sent = fake.sent.lock().unwrap().clone();
    assert!(
        sent[0].contains("הקושי הראשוני הוא רגשי"),
        "the decision goes out with the summary"
    );
    // Against the outcome: met with an emotional primary axis is pointed out before export.
    core.set_dsm_outcome(&case, Some(dv_domain::DsmOutcome::Met))
        .unwrap();
    let check = core.check_export(&case).unwrap();
    assert!(
        check
            .completeness
            .iter()
            .any(|n| n.section == "summary" && n.text.contains("הקושי הראשוני הוא רגשי")),
        "{:?}",
        check.completeness
    );
    core.set_primary_axis(&case, None).unwrap();
    assert!(core.case_detail(&case).unwrap().meta.primary_axis.is_none());
}

/// D-230: the check of the whole report reads the approved text and her decisions, and each
/// note points at its section; it never blocks the file.
#[test]
fn the_report_is_checked_for_what_is_missing_before_the_file_goes_out() {
    let (_dir, mut core, case) = setup(None);
    core.save_scores(&case, None, &sheet("ados_2", None, &[("total", 11.0)]))
        .unwrap();
    core.set_dsm_outcome(&case, Some(dv_domain::DsmOutcome::NotMet))
        .unwrap();
    core.add_own_paragraph(&case, "communication", "ב-ADOS נצפה קשר עין לא עקבי.")
        .unwrap();
    core.add_own_paragraph(&case, "diagnoses", "הפרעה בספקטרום האוטיסטי.")
        .unwrap();
    core.add_own_paragraph(&case, "recommendations", "המשך טיפול רגשי.")
        .unwrap();
    let check = core.check_export(&case).unwrap();
    assert!(check.blocking.is_empty());
    let said = |section: &str, words: &str| {
        check
            .completeness
            .iter()
            .any(|n| n.section == section && n.text.contains(words))
    };
    assert!(
        said("communication", "איזה מודול"),
        "{:?}",
        check.completeness
    );
    assert!(said("communication", "נקודת החתך"));
    assert!(said("diagnoses", "אינם מתקיימים"));
    // A proposal that is not approved is not part of the report, and is not read.
    assert!(!said("recommendations", "ביטוח לאומי"));
}
