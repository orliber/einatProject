//! The case view, the chat and the paragraphs of the draft.

use super::*;

/// Sections that sum up the body rather than add to it (G2).
/// The section the ADOS description is written in.
const ADOS_SECTION: &str = "communication";

pub(crate) const CLOSING_SECTIONS: &[&str] = &[
    "summary",
    "diagnoses",
    "recommendations",
    "signature",
    "dsm",
];

impl Core {
    pub fn case_detail(&mut self, case_id: &str) -> Result<CaseDetail, CoreError> {
        let structure = structure_for(self.vault_ref()?, case_id)?;
        // Each case she opens is in the log once a session (L3; regulation 10's access record).
        if !self.opened_cases.contains(case_id) {
            self.vault_mut()?.record(
                AuditEvent::CaseOpened,
                Some(case_id),
                &serde_json::json!({}),
            )?;
            self.opened_cases.insert(case_id.to_owned());
        }
        // Her learned style, opened and parsed once for the whole view (PERF-5).
        let style = style::LoadedStyle::load(self.vault_ref()?)?;
        // What she usually changes in the AI's wording (ST9); only with the profile on.
        let habits = if style.model().is_some() {
            self.style_habits().unwrap_or_default()
        } else {
            dv_style::EditModel::default()
        };
        let sample = self.is_sample(case_id)?;
        // The case's notes (D-161), read from its sealed row the first time this session
        // (D-193). The vault and the notes side by side (two fields of the core).
        self.vault_ref()?;
        self.case_notes(case_id)?;
        let v = self.vault.as_ref().ok_or(CoreError::Locked)?;
        let kept = self.notes.get(case_id).ok_or(CoreError::Locked)?;
        let meta = v.case_meta(case_id)?;
        let identities = v.identities(case_id)?;
        let masks = v.masks(case_id)?;
        let inputs = v.inputs(case_id)?;
        let practitioner = v.practitioner()?.names.first().cloned();
        let routing = Core::material_routing(v, &structure, case_id, &inputs)?;
        // Round 31: what no material feeds yet, and the order of the previous assessments.
        let missing: Vec<String> = sorting::sortable(&structure)
            .iter()
            .filter(|s| !routing.iter().any(|r| r.feeds.contains(&s.key)))
            .map(|s| s.title.clone())
            .collect();
        let with_record: Vec<&dv_domain::CaseInput> = inputs
            .iter()
            .filter(|i| {
                routing
                    .iter()
                    .any(|r| r.input_id == i.id && r.record.is_some())
            })
            .collect();
        let keys = with_record
            .iter()
            .map(|i| sorting::prior_key(v, case_id, i))
            .collect::<Result<Vec<_>, _>>()?;
        let prior_order: Vec<String> = dv_domain::record_order(&keys)
            .into_iter()
            .filter_map(|k| with_record.get(k).map(|i| i.id.clone()))
            .collect();
        let sheets = score_sheets(v, case_id, &inputs)?;
        let style_model = style.model();
        let interpretations = style::InterpretationCheck::with(style.interpretations(), &sheets);
        // This case's own dates: not the whole case list and recycle bin for two numbers.
        let (created_at, updated_at) = v.case_times(case_id)?;
        let retention_default = retention::default_until(created_at, updated_at, meta.age.as_ref());
        let sortable: Vec<&str> = sorting::sortable(&structure)
            .iter()
            .map(|s| s.key.as_str())
            .collect();
        let with_versions = v.drafts_with_versions(case_id)?;
        // One name for one thing (ST10): hers from her past reports, else the report's own.
        let her_terms = style.terms();
        // Each section's paragraphs are read (and decrypted) once, for the checks across the
        // report and for the view (deep review 3.6).
        let mut shown: std::collections::HashMap<String, Vec<dv_domain::DraftParagraph>> =
            std::collections::HashMap::new();
        let mut report: Vec<(String, String, String)> = Vec::new();
        for s in structure.sections() {
            let drafts: Vec<_> = v
                .drafts(case_id, &s.key)?
                .into_iter()
                .filter(|d| matches!(d.status, DraftStatus::Proposed | DraftStatus::Approved))
                .collect();
            report.extend(
                drafts
                    .iter()
                    .map(|d| (s.key.clone(), d.id.clone(), d.text_tagged.clone())),
            );
            shown.insert(s.key.clone(), drafts);
        }
        let report_texts: Vec<String> = report.iter().map(|(_, _, t)| t.clone()).collect();
        // What the body of the report says (G2): the sections a recommendation rests on.
        let body: Vec<&str> = report
            .iter()
            .filter(|(k, _, _)| !CLOSING_SECTIONS.contains(&k.as_str()))
            .map(|(_, _, t)| t.as_str())
            .collect();
        let report_terms = dv_style::terms::usual(report_texts.iter().map(String::as_str), 1);
        // What a closing section is also written from (D-162): the approved closing sections
        // that go with it, and the key scores worked out here. A number quoted from them is
        // a known number, here as when the answer came.
        let approved_closing: Vec<(String, String)> = DERIVED_SECTIONS
            .iter()
            .flat_map(|key| {
                shown
                    .get(*key)
                    .into_iter()
                    .flatten()
                    .filter(|d| d.status == DraftStatus::Approved)
                    .map(|d| ((*key).to_owned(), d.text_tagged.clone()))
            })
            .collect();
        let key_scores = key_scores_text(v, &sheets)?;
        // Every paragraph on the page with its stored wording, for the notes kept about it
        // (D-161). The stored wording, not the names put back: correcting a name keeps them.
        let mut on_page: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        // The scores the body gives (D-219), read once and only when the summary has text.
        let summary_body: std::cell::OnceCell<Vec<dv_domain::ScoreMention>> =
            std::cell::OnceCell::new();
        // Her past reports, read only when a paragraph of hers is long enough to be a copy.
        // Read afresh each time (about 30 ms with twenty long reports, measured): text of
        // other children's reports is not kept in memory between calls.
        let copied = if shown
            .values()
            .flatten()
            .any(|d| d.author == Author::User && d.text_tagged.split_whitespace().count() >= 20)
        {
            style::CopyCheck::load(v, case_id)?
        } else {
            None
        };
        let mut sections = Vec::new();
        for part in &structure.parts {
            for s in &part.sections {
                let mut rests_on = body.clone();
                rests_on.extend(
                    approved_closing
                        .iter()
                        .filter(|(key, _)| closing_passed_to(&s.key).contains(&key.as_str()))
                        .map(|(_, text)| text.as_str()),
                );
                if gets_key_scores(&s.key) {
                    rests_on.extend(key_scores.as_deref());
                }
                let paragraphs: Vec<ParagraphView> = shown
                    .remove(&s.key)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|d| {
                        let unfounded = unfounded_numbers(&d, &s.key, s.mode, &inputs, &rests_on);
                        let text = shown_paragraph(
                            &d.text_tagged,
                            d.author,
                            &identities,
                            practitioner.as_deref(),
                            &masks,
                        );
                        // Proofreading (D-167), of the text as she sees it: advice for the
                        // finish, never a warning, so it holds nothing back. Not the signature,
                        // whose lines are a name and titles.
                        let polish = if s.key == "signature" {
                            Vec::new()
                        } else {
                            dv_domain::polish_notes(&text)
                        };
                        // Every score in the text against the score table, each time (AI-6).
                        // And an age that is not the child's age in the details. Each line
                        // with what it is about, said where it is made (D-161).
                        let tag = |kind: NoteKind, lines: Vec<String>| {
                            lines
                                .into_iter()
                                .map(move |l| ParagraphNote::new(kind, l))
                                .collect::<Vec<_>>()
                        };
                        let mut notes: Vec<ParagraphNote> =
                            dv_domain::check_scores_tagged(&d.text_tagged, &sheets)
                                .into_iter()
                                .map(|(kind, line)| {
                                    let kind = match kind {
                                        dv_domain::ScoreNoteKind::Mismatch => {
                                            NoteKind::ScoreMismatch
                                        }
                                        dv_domain::ScoreNoteKind::BandWord => NoteKind::BandWord,
                                        dv_domain::ScoreNoteKind::Percentile => {
                                            NoteKind::Percentile
                                        }
                                        dv_domain::ScoreNoteKind::Cutoff => NoteKind::Cutoff,
                                    };
                                    ParagraphNote::new(kind, line)
                                })
                                .collect();
                        notes.extend(tag(
                            NoteKind::Age,
                            dv_domain::check_age(&d.text_tagged, meta.age),
                        ));
                        notes.extend(tag(
                            NoteKind::Gender,
                            dv_domain::check_gender(&d.text_tagged, meta.child_gender),
                        ));
                        notes.extend(tag(
                            NoteKind::Grade,
                            dv_domain::check_grade(
                                &d.text_tagged,
                                &report
                                    .iter()
                                    .filter(|(_, _, t)| *t != d.text_tagged)
                                    .map(|(_, _, t)| t.as_str())
                                    .collect::<Vec<_>>(),
                            ),
                        ));
                        if s.key == "recommendations" {
                            notes.extend(tag(
                                NoteKind::RecommendationBasis,
                                dv_domain::check_recommendations(&d.text_tagged, &body),
                            ));
                        }
                        // The summary against the body (D-219), whoever wrote it and also
                        // once approved: a score that is not the body's, then any other
                        // number the body does not hold. A proposal of the AI already has
                        // the second from the check of its sources.
                        if s.key == "summary" {
                            let mut lines = dv_domain::check_summary_scores_with(
                                &d.text_tagged,
                                summary_body.get_or_init(|| dv_domain::body_scores(&body)),
                            );
                            if !(d.author == Author::Ai && d.status == DraftStatus::Proposed) {
                                let plain = without_tags(&d.text_tagged);
                                for n in dv_ai::numbers_not_in(&plain, &rests_on) {
                                    if !lines.iter().any(|l| l.contains(&format!(" {n}, ובגוף")))
                                    {
                                        lines.push(format!(
                                            "המספר {n} כתוב בסיכום ולא מופיע בגוף הדוח – לבדוק"
                                        ));
                                    }
                                }
                            }
                            notes.extend(tag(NoteKind::SummaryNumber, lines));
                        }
                        // A level in the DSM section that is not the one she set (round 43).
                        if s.key == "dsm" {
                            notes.extend(tag(
                                NoteKind::DsmSeverity,
                                dv_domain::check_dsm_severity(
                                    &d.text_tagged,
                                    meta.dsm_severity.as_ref(),
                                ),
                            ));
                        }
                        // The opposite of the outcome she set (D-221), where it is said.
                        if matches!(s.key.as_str(), "dsm" | "summary") {
                            notes.extend(tag(
                                NoteKind::DsmOutcome,
                                dv_domain::check_dsm_outcome(&d.text_tagged, meta.dsm_outcome),
                            ));
                        }
                        notes.extend(tag(
                            NoteKind::Term,
                            dv_style::terms::notes(&d.text_tagged, her_terms, &report_terms),
                        ));
                        notes.extend(tag(
                            NoteKind::Interpretation,
                            interpretations.notes(&d.text_tagged),
                        ));
                        notes.extend(tag(NoteKind::NumberNotInSources, unfounded));
                        // A paragraph of hers that is mostly a paragraph of another child's
                        // report (D-231): her habit of writing over an old report is where
                        // most mistakes come from. Not the signature.
                        if d.author == Author::User && s.key != "signature" {
                            if let Some(check) = &copied {
                                notes.extend(tag(
                                    NoteKind::PastReportOverlap,
                                    check.note(&d.text_tagged).into_iter().collect(),
                                ));
                            }
                        }
                        let warnings: Vec<String> = notes.iter().map(|n| n.text.clone()).collect();
                        // What the answer and the check against the sources said about this
                        // wording (D-161), then the proofreading. Nothing is said twice.
                        for n in kept.of_paragraph(&d.id, &d.text_tagged) {
                            if !notes.contains(&n) {
                                notes.push(n);
                            }
                        }
                        notes.extend(tag(NoteKind::Polish, polish.clone()));
                        on_page.insert(d.id.clone(), d.text_tagged.clone());
                        ParagraphView {
                            has_versions: with_versions.contains(&d.id),
                            id: d.id,
                            text,
                            polish,
                            notes,
                            status: d.status,
                            by_ai: d.author == Author::Ai,
                            sources: d
                                .source_refs
                                .iter()
                                .map(|r| {
                                    inputs.iter().find(|i| &i.id == r).map_or_else(
                                        || r.clone(),
                                        |i| format!("{} · {}", i.kind.label_he(), i.title),
                                    )
                                })
                                .collect(),
                            warnings,
                            style_note: style_model
                                .filter(|_| {
                                    d.author == Author::Ai && d.status == DraftStatus::Proposed
                                })
                                .and_then(|m| style::style_note(m, &s.key, &d.text_tagged)),
                            style: style_model
                                .filter(|_| {
                                    d.author == Author::Ai && d.status == DraftStatus::Proposed
                                })
                                .map(|m| {
                                    let shown = |t: &str| {
                                        restore(t, &identities, practitioner.as_deref(), &masks)
                                    };
                                    StyleHint {
                                        fit: m.fidelity(&s.key, &d.text_tagged),
                                        details: m.differences(&s.key, &d.text_tagged),
                                        ask: m.closer_ask(&s.key, &d.text_tagged),
                                        marks: habits
                                            .marks(&d.text_tagged)
                                            .into_iter()
                                            .map(|k| StyleMark {
                                                from: shown(&k.from),
                                                to: shown(&k.to),
                                            })
                                            .collect(),
                                    }
                                }),
                            replaces: d.replaces,
                        }
                    })
                    .collect();
                let source_count =
                    u32::try_from(routing.iter().filter(|r| r.feeds.contains(&s.key)).count())
                        .unwrap_or(0);
                let approved = paragraphs.iter().any(|p| p.status == DraftStatus::Approved);
                let guide = guides::guide_with(v, &meta, s, Some(&style))?;
                sections.push(SectionView {
                    key: s.key.clone(),
                    title: s.title.clone(),
                    part: part.title.clone(),
                    source_count,
                    sortable: sortable.contains(&s.key.as_str()),
                    paragraphs,
                    approved,
                    mode: s.mode,
                    subheadings: dv_domain::subheadings(&guide.text()),
                    guide: guide.general,
                    guide_is_default: guide.is_default,
                    guide_learned_from: guide.learned_from,
                    case_guide: guide.case,
                    notes: kept.section(&s.key),
                });
            }
        }
        // Notes about a wording that is gone are dropped with it, in the vault too.
        self.prune_notes(case_id, &on_page)?;
        Ok(CaseDetail {
            id: case_id.to_owned(),
            meta,
            identities,
            inputs,
            routing,
            sections,
            retention_default,
            sample,
            missing,
            prior_order,
        })
    }

    pub fn chat(&mut self, case_id: &str, section_key: &str) -> Result<Vec<ChatView>, CoreError> {
        let v = self.vault_ref()?;
        let identities = v.identities(case_id)?;
        let masks = v.masks(case_id)?;
        let practitioner = v.practitioner()?.names.first().cloned();
        Ok(v.messages(case_id, section_key)?
            .into_iter()
            .map(|m| ChatView {
                role: if m.role == ChatRole::User {
                    "user".to_owned()
                } else {
                    "assistant".to_owned()
                },
                text: restore(&m.text_tagged, &identities, practitioner.as_deref(), &masks),
                hidden: m.hidden,
                demo: m.demo,
            })
            .collect())
    }

    pub fn approve_paragraph(&mut self, case_id: &str, draft_id: &str) -> Result<(), CoreError> {
        // Approved as written: what the AI wrote was accepted (learned once, while waiting).
        let draft = style::find_draft(self.vault_ref()?, case_id, draft_id)?
            .filter(|d| d.status == DraftStatus::Proposed);
        self.vault_mut()?
            .set_draft_status(case_id, draft_id, DraftStatus::Approved)?;
        self.learn_from_approval(&draft.into_iter().collect::<Vec<_>>());
        Ok(())
    }

    /// "✓ לאשר" on the report page: the paragraphs she sees waiting, in one call, learned
    /// from once. Approving them one by one loaded and saved the style learning for each
    /// paragraph, which made a long section slow to approve (D-136).
    pub fn approve_paragraphs(
        &mut self,
        case_id: &str,
        draft_ids: &[String],
    ) -> Result<u32, CoreError> {
        let mut waiting = Vec::new();
        for id in draft_ids {
            if let Some(d) = style::find_draft(self.vault_ref()?, case_id, id)?
                .filter(|d| d.status == DraftStatus::Proposed)
            {
                waiting.push(d);
            }
        }
        let v = self.vault_mut()?;
        for d in &waiting {
            v.set_draft_status(case_id, &d.id, DraftStatus::Approved)?;
        }
        self.learn_from_approval(&waiting);
        Ok(u32::try_from(waiting.len()).unwrap_or(u32::MAX))
    }

    /// "✓ לאשר את כל הטיוטות" (D-139): of the paragraphs she saw waiting, only those still
    /// clean as the core sees them now: no note but proofreading (D-161: a warning, what the
    /// answer's scan found, a verdict of the check against the sources that is not
    /// "supported"), and not a new wording of an approved paragraph. What the screen showed
    /// may be older than the case.
    pub fn approve_clean_paragraphs(
        &mut self,
        case_id: &str,
        draft_ids: &[String],
    ) -> Result<u32, CoreError> {
        let clean: std::collections::HashSet<String> = self
            .case_detail(case_id)?
            .sections
            .into_iter()
            .flat_map(|s| s.paragraphs)
            .filter(|p| {
                p.status == DraftStatus::Proposed
                    && p.notes.iter().all(|n| n.kind == NoteKind::Polish)
                    && p.replaces.is_none()
            })
            .map(|p| p.id)
            .collect();
        let ids: Vec<String> = draft_ids
            .iter()
            .filter(|id| clean.contains(id.as_str()))
            .cloned()
            .collect();
        self.approve_paragraphs(case_id, &ids)
    }

    /// "אישור כל הטיוטה": every paragraph still waiting in the section, as it stands.
    pub fn approve_section(&mut self, case_id: &str, section_key: &str) -> Result<u32, CoreError> {
        let v = self.vault_mut()?;
        let waiting: Vec<dv_domain::DraftParagraph> = v
            .drafts(case_id, section_key)?
            .into_iter()
            .filter(|d| d.status == DraftStatus::Proposed)
            .collect();
        for d in &waiting {
            v.set_draft_status(case_id, &d.id, DraftStatus::Approved)?;
        }
        self.learn_from_approval(&waiting);
        Ok(u32::try_from(waiting.len()).unwrap_or(u32::MAX))
    }

    pub fn reject_paragraph(&mut self, case_id: &str, draft_id: &str) -> Result<(), CoreError> {
        Ok(self
            .vault_mut()?
            .set_draft_status(case_id, draft_id, DraftStatus::Rejected)?)
    }

    /// Manual edit: the text (with real names) is stored tagged, every other word of hers
    /// kept (D-126).
    pub fn edit_paragraph(
        &mut self,
        case_id: &str,
        draft_id: &str,
        text: &str,
    ) -> Result<(), CoreError> {
        // All the text deleted: the paragraph goes away (D-036).
        if text.trim().is_empty() {
            return self.reject_paragraph(case_id, draft_id);
        }
        let tagged = self.learn_to_keep(case_id, text)?;
        let before = style::find_draft(self.vault_ref()?, case_id, draft_id)?;
        self.vault_mut()?.edit_draft(case_id, draft_id, &tagged)?;
        self.learn_from_draft_edit(before, &tagged);
        Ok(())
    }

    /// Her edit, saved from an editor that was opened on `opened_with` (the text as she saw it).
    /// If the paragraph changed meanwhile (an editor left open while another one saved, or a
    /// new wording came in), her text is still saved and the newer wording is kept among the
    /// earlier versions, as every edit keeps the one before it (D-046). Returns `true` then, so
    /// the page can tell her that two wordings exist and where the other one is.
    pub fn edit_paragraph_opened(
        &mut self,
        case_id: &str,
        draft_id: &str,
        text: &str,
        opened_with: Option<&str>,
    ) -> Result<bool, CoreError> {
        let changed_meanwhile = match opened_with {
            None => false,
            Some(seen) => {
                let v = self.vault_ref()?;
                match style::find_draft(v, case_id, draft_id)? {
                    None => false,
                    Some(d) => {
                        let identities = v.identities(case_id)?;
                        let masks = v.masks(case_id)?;
                        let practitioner = v.practitioner()?.names.first().cloned();
                        let now = shown_paragraph(
                            &d.text_tagged,
                            d.author,
                            &identities,
                            practitioner.as_deref(),
                            &masks,
                        );
                        now.trim() != seen.trim()
                    }
                }
            }
        };
        self.edit_paragraph(case_id, draft_id, text)?;
        Ok(changed_meanwhile && !text.trim().is_empty())
    }

    /// A paragraph's earlier wordings, newest first, names restored (D-046).
    pub fn paragraph_versions(
        &mut self,
        case_id: &str,
        draft_id: &str,
    ) -> Result<Vec<ParagraphVersionView>, CoreError> {
        let v = self.vault_ref()?;
        let identities = v.identities(case_id)?;
        let masks = v.masks(case_id)?;
        let practitioner = v.practitioner()?.names.first().cloned();
        Ok(v.draft_versions(case_id, draft_id)?
            .into_iter()
            .map(|d| ParagraphVersionView {
                id: d.id,
                saved_at: d.saved_at,
                by_ai: d.author == Author::Ai,
                text: shown_paragraph(
                    &d.text_tagged,
                    d.author,
                    &identities,
                    practitioner.as_deref(),
                    &masks,
                ),
            })
            .collect())
    }

    /// Bring back an earlier wording; the current one is kept as a version (D-046).
    pub fn restore_paragraph_version(
        &mut self,
        case_id: &str,
        draft_id: &str,
        version_id: &str,
    ) -> Result<(), CoreError> {
        Ok(self
            .vault_mut()?
            .restore_draft_version(case_id, draft_id, version_id)?)
    }

    pub fn add_own_paragraph(
        &mut self,
        case_id: &str,
        section_key: &str,
        text: &str,
    ) -> Result<(), CoreError> {
        self.add_own_paragraph_at(case_id, section_key, text, None)
    }

    /// Her own paragraph, stored tagged and approved. `at`: `None` = at the end of the section,
    /// `Some(None)` = first, `Some(Some(id))` = right after that paragraph (D-036).
    pub fn add_own_paragraph_at(
        &mut self,
        case_id: &str,
        section_key: &str,
        text: &str,
        at: Option<Option<&str>>,
    ) -> Result<(), CoreError> {
        let tagged = self.learn_to_keep(case_id, text)?;
        let v = self.vault_mut()?;
        let d = v.add_draft(case_id, section_key, &tagged, Author::User, &[])?;
        v.set_draft_status(case_id, &d.id, DraftStatus::Approved)?;
        if let Some(after) = at {
            v.place_draft(case_id, &d.id, after)?;
        }
        Ok(())
    }

    /// The ADOS-2 items with their endings (D-222), worded for the case's child.
    pub fn ados_items(&mut self, case_id: &str) -> Result<Vec<dv_domain::AdosItem>, CoreError> {
        let meta = self.vault_ref()?.case_meta(case_id)?;
        Ok(dv_domain::ados_items(meta.child_gender))
    }

    /// Her ADOS choices as paragraphs of the communication section (D-222): one for each part
    /// that has a choice, under the part's sub-heading, stored as her own approved
    /// paragraphs, in the parts' order, at the end of the section. The sentences are fixed
    /// wording put together in code: nothing is sent, and no AI writes them. Returns how many
    /// paragraphs were added. Refused for a case whose report has no such section.
    pub fn add_ados_paragraphs(
        &mut self,
        case_id: &str,
        choices: &[dv_domain::AdosChoice],
    ) -> Result<u32, CoreError> {
        let v = self.vault_ref()?;
        if crate::structure_for(v, case_id)?
            .section(ADOS_SECTION)
            .is_none()
        {
            return Err(CoreError::NotFound("הסעיף".to_owned()));
        }
        let gender = v.case_meta(case_id)?.child_gender;
        let paragraphs = dv_domain::ados_paragraphs(choices, gender)
            .map_err(|_| CoreError::Refused("הבחירה לא נמצאה ברשימת הפריטים.".to_owned()))?;
        if paragraphs.is_empty() {
            return Err(CoreError::Refused("לא נבחר אף פריט.".to_owned()));
        }
        // A paragraph already in the section, as she sees it, is not added again: choosing the
        // same item twice never doubles its sentence (the walkthrough of 2026-12-08).
        let present: Vec<String> = {
            let identities = v.identities(case_id)?;
            let masks = v.masks(case_id)?;
            let practitioner = v.practitioner()?.names.first().cloned();
            v.drafts(case_id, ADOS_SECTION)?
                .iter()
                .filter(|d| matches!(d.status, DraftStatus::Proposed | DraftStatus::Approved))
                .map(|d| {
                    shown_paragraph(
                        &d.text_tagged,
                        d.author,
                        &identities,
                        practitioner.as_deref(),
                        &masks,
                    )
                    .trim()
                    .to_owned()
                })
                .collect()
        };
        let mut added = 0u32;
        for (heading, text) in paragraphs {
            let whole = dv_domain::with_subheading(&text, &heading);
            if present.iter().any(|p| p == whole.trim()) {
                continue;
            }
            self.add_own_paragraph(case_id, ADOS_SECTION, &whole)?;
            added += 1;
        }
        if added == 0 {
            return Err(CoreError::Refused(
                "המשפטים שבחרת כבר נמצאים בסעיף.".to_owned(),
            ));
        }
        Ok(added)
    }

    /// Her bank of wording for the case (D-227): the decisions of each section of its
    /// report, worded for its child (name, gender, age) and with the scores of its sheets.
    /// Read on her computer only; nothing is sent.
    pub fn phrase_bank(&mut self, case_id: &str) -> Result<Vec<dv_domain::BankGroup>, CoreError> {
        let v = self.vault_ref()?;
        let structure = crate::structure_for(v, case_id)?;
        let meta = v.case_meta(case_id)?;
        let name = child_first_name(&v.identities(case_id)?);
        let sheets = score_sheets(v, case_id, &v.inputs(case_id)?)?;
        let groups = dv_domain::bank_groups(&dv_domain::BankContext {
            gender: meta.child_gender,
            name: name.as_deref(),
            age: meta.age.map(dv_domain::Age::in_words),
            sheets: &sheets,
        });
        Ok(groups
            .into_iter()
            .filter(|g| structure.contains(&g.section))
            .collect())
    }

    /// Her choices from the bank as paragraphs of `section_key` (D-227), stored as her own
    /// approved paragraphs at the end of the section, in the bank's order. Fixed wording put
    /// together in code: nothing is sent, and no AI writes it. Returns how many paragraphs
    /// were added; one already in the section is not added twice.
    pub fn add_bank_paragraphs(
        &mut self,
        case_id: &str,
        section_key: &str,
        choices: &[dv_domain::BankChoice],
    ) -> Result<u32, CoreError> {
        let groups = self.phrase_bank(case_id)?;
        if !groups.iter().any(|g| g.section == section_key) {
            return Err(CoreError::NotFound("הסעיף".to_owned()));
        }
        let paragraphs = dv_domain::bank_paragraphs(&groups, section_key, choices)
            .map_err(|_| CoreError::Refused("הבחירה לא נמצאה ברשימת הניסוחים.".to_owned()))?;
        if paragraphs.is_empty() {
            return Err(CoreError::Refused("לא נבחר אף ניסוח.".to_owned()));
        }
        let present: Vec<String> = {
            let v = self.vault_ref()?;
            let identities = v.identities(case_id)?;
            let masks = v.masks(case_id)?;
            let practitioner = v.practitioner()?.names.first().cloned();
            v.drafts(case_id, section_key)?
                .iter()
                .filter(|d| matches!(d.status, DraftStatus::Proposed | DraftStatus::Approved))
                .map(|d| {
                    shown_paragraph(
                        &d.text_tagged,
                        d.author,
                        &identities,
                        practitioner.as_deref(),
                        &masks,
                    )
                    .trim()
                    .to_owned()
                })
                .collect()
        };
        let mut added = 0u32;
        for text in paragraphs {
            if present.iter().any(|p| p == text.trim()) {
                continue;
            }
            self.add_own_paragraph(case_id, section_key, &text)?;
            added += 1;
        }
        if added == 0 {
            return Err(CoreError::Refused(
                "הניסוחים שבחרת כבר נמצאים בסעיף.".to_owned(),
            ));
        }
        Ok(added)
    }

    // ------------------------------------------------------------ AI: prepare → approve → send
}

/// The child's first name, as her sentences use it: the first word of the name in the case.
fn child_first_name(identities: &[dv_domain::Identity]) -> Option<String> {
    identities
        .iter()
        .find(|i| i.role == Role::Child)
        .and_then(|i| i.value.split_whitespace().next())
        .map(str::to_owned)
}

/// A stored paragraph (or an earlier wording of one) as she sees it and exports it: hers with
/// her kept words as she wrote them (D-126), Claude's with every other tag put back.
pub(crate) fn shown_paragraph(
    text_tagged: &str,
    author: Author,
    identities: &[dv_domain::Identity],
    practitioner: Option<&str>,
    masks: &[dv_domain::MaskEntry],
) -> String {
    if author == Author::User {
        dv_privacy::restore::restore_hers(text_tagged, identities, practitioner, masks)
    } else {
        restore(text_tagged, identities, practitioner, masks)
    }
}

/// A stored paragraph as it goes into a request (D-126): hers back as she wrote it, so the
/// filter reads her words in their own context and hides exactly what it hid when she wrote
/// them; Claude's as stored. A kept-words tag anywhere else is never put back: the filter
/// reads it as plain words and the gate refuses it.
pub(crate) fn paragraph_to_send(
    v: &Vault,
    case_id: &str,
    d: &dv_domain::DraftParagraph,
) -> Result<String, CoreError> {
    if d.author != Author::User {
        return Ok(d.text_tagged.clone());
    }
    Ok(dv_privacy::restore::her_text_to_send(
        &d.text_tagged,
        &v.identities(case_id)?,
        v.practitioner()?.names.first().map(String::as_str),
        &v.masks(case_id)?,
    ))
}

/// `text` without its tags ("[שם_2]"): a tag's number is no number of the report.
fn without_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let (before, from) = rest.split_at(open);
        out.push_str(before);
        match from.find(']') {
            Some(close) => rest = from.get(close + 1..).unwrap_or_default(),
            None => {
                rest = from;
                break;
            }
        }
        if rest.is_empty() {
            break;
        }
    }
    out.push_str(rest);
    out
}

/// A number the AI wrote that nothing the paragraph rests on holds (D-150): the same check as
/// when the answer came (`dv_ai::parse_section`), made again each time like the scores, so the
/// note is still on the page, and "approve all" still holds the paragraph back, after a reload.
/// The materials it cites; for a closing section the body of the report, the closing sections
/// that went with it and the key scores (D-162). Her own sections are worded from her points,
/// which are not kept, so they are not checked here.
fn unfounded_numbers(
    d: &dv_domain::DraftParagraph,
    section_key: &str,
    mode: dv_domain::SectionMode,
    inputs: &[dv_domain::CaseInput],
    body: &[&str],
) -> Vec<String> {
    // The DSM section's numbers are the level she set and the codes, which have their own
    // check (`check_dsm_severity`), not anything a material says.
    if d.author != Author::Ai
        || d.status != DraftStatus::Proposed
        || mode == dv_domain::SectionMode::Own
        || section_key == "dsm"
    {
        return Vec::new();
    }
    // Worded from her points in a section with no material (D-210): the points are not
    // kept, and the number check made when the answer came is kept with the paragraph.
    if d.source_refs.is_empty() && !DERIVED_SECTIONS.contains(&section_key) {
        return Vec::new();
    }
    let rests_on: Vec<&str> = if DERIVED_SECTIONS.contains(&section_key) {
        body.to_vec()
    } else {
        d.source_refs
            .iter()
            .filter_map(|r| inputs.iter().find(|i| &i.id == r))
            .map(|i| i.content.as_str())
            .collect()
    };
    dv_ai::numbers_not_in(&d.text_tagged, &rests_on)
        .into_iter()
        .map(|n| format!("המספר {n} לא מופיע במקורות שצוינו – לבדוק"))
        .collect()
}
