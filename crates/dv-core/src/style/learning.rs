//! What is learned from her edits, approvals and final reports, and the suggestions made of it (D-052).

use super::*;
use crate::structure_for;

impl Core {
    /// Learn from her edit of the AI's paragraph in `section`: the changes she made, and her
    /// final wording into the style model. Local only (D-052).
    pub(crate) fn learn_from_edit(
        &mut self,
        section: &str,
        before: &str,
        after: &str,
    ) -> Result<(), CoreError> {
        let mut learning = self.learning()?;
        learning.observe_edit(section, before, after);
        let mut local = local_style(self.vault_ref()?)?;
        local.note_fit(section, before);
        local.model.observe_edit(section, after);
        let v = self.vault_mut()?;
        v.save_style_learning(&json(&learning)?)?;
        v.set_secret(LOCAL_STYLE_KEY, &json(&local)?)?;
        Ok(())
    }

    /// Her manual edit of a paragraph Claude wrote: learn from it (never blocks the edit).
    pub(crate) fn learn_from_draft_edit(&mut self, old: Option<DraftParagraph>, new_tagged: &str) {
        if let Some(old) = old.filter(|d| d.author == Author::Ai) {
            // Learning is a convenience: an error here must not lose her edit.
            let _ = self.learn_from_edit(&old.section_key, &old.text_tagged, new_tagged);
        }
    }

    /// She approved the AI's paragraphs as written: the phrases in them were accepted. Never
    /// blocks the approval.
    pub(crate) fn learn_from_approval(&mut self, approved: &[DraftParagraph]) {
        let ai: Vec<&DraftParagraph> = approved.iter().filter(|d| d.author == Author::Ai).collect();
        if ai.is_empty() {
            return;
        }
        let Ok(mut learning) = self.learning() else {
            return;
        };
        for d in &ai {
            learning.observe_approval(&d.text_tagged);
        }
        if let (Ok(doc), Ok(v)) = (json(&learning), self.vault_mut()) {
            let _ = v.save_style_learning(&doc);
        }
        // How close they were to her writing, as written.
        let Ok(mut local) = self.vault_ref().and_then(local_style) else {
            return;
        };
        for d in &ai {
            local.note_fit(&d.section_key, &d.text_tagged);
        }
        if let (Ok(doc), Ok(v)) = (json(&local), self.vault_mut()) {
            let _ = v.set_secret(LOCAL_STYLE_KEY, &doc);
        }
    }

    /// The report she finished (exported): every approved paragraph she wrote or edited teaches
    /// the style model at full weight, once per case. The AI's paragraphs she approved as they
    /// were teach nothing: they are the model's writing, and would pull her figures toward it
    /// (C6). Numbers only; never blocks the export.
    pub(crate) fn learn_from_final(&mut self, case_id: &str) {
        let _ = self.try_learn_from_final(case_id);
    }

    pub(super) fn try_learn_from_final(&mut self, case_id: &str) -> Result<(), CoreError> {
        let structure = structure_for(self.vault_ref()?, case_id)?;
        let v = self.vault_ref()?;
        let mut parts: Vec<(String, String)> = Vec::new();
        for section in structure.sections().filter(|s| s.key != "signature") {
            for d in v.drafts(case_id, &section.key)? {
                // An edit makes the paragraph hers (`author` user), as her own paragraphs are.
                if d.status == DraftStatus::Approved && d.author == Author::User {
                    parts.push((section.key.clone(), d.text_tagged));
                }
            }
        }
        let key = final_key(v, case_id);
        let mut local = local_style(v)?;
        local.model.observe_final(
            &key,
            parts.iter().map(|(s, t)| (Some(s.as_str()), t.as_str())),
        );
        self.vault_mut()?
            .set_secret(LOCAL_STYLE_KEY, &json(&local)?)?;
        // D-232: the report also joins "הדוחות שלי". Best effort: the figures above are kept
        // even when its text could not be neutralized to the end.
        let titles: Vec<(String, String)> = structure
            .sections()
            .map(|s| (s.key.clone(), s.title.clone()))
            .collect();
        let _ = self.keep_final_source(case_id, &parts, &titles);
        Ok(())
    }

    /// The report she finished, kept among her reports (D-232): her own approved paragraphs,
    /// section by section, neutralized exactly as an uploaded report is (roles for names, no
    /// numbers), under an id that does not name the case. From then on its recurring
    /// phrases, fixed sentences, openings, order of topics, diagnoses and recommendations are
    /// found on her computer like those of the reports she uploaded. Nothing is sent: a
    /// finished report is read by the AI only when she asks for an analysis in "הסגנון שלי".
    ///
    /// The paragraphs the AI wrote and she approved as they were are left out (C6): they
    /// would teach the program the model's wording as hers. A report with too little of her
    /// own writing is not kept, and an earlier copy of it is removed.
    fn keep_final_source(
        &mut self,
        case_id: &str,
        parts: &[(String, String)],
        titles: &[(String, String)],
    ) -> Result<(), CoreError> {
        let id = final_source_id(self.vault_ref()?, case_id);
        let mut by_section: Vec<(String, Vec<&str>)> = Vec::new();
        for (section, text) in parts {
            match by_section.iter_mut().find(|(k, _)| k == section) {
                Some((_, list)) => list.push(text),
                None => by_section.push((section.clone(), vec![text])),
            }
        }
        let neutral = self.with_style_ctx(|ctx, _| {
            let mut out = Vec::new();
            for (section, texts) in &by_section {
                let (scored, _) = tag_scores(&tags_to_roles(&texts.join("\n\n")));
                let (text, _, _) = neutralize(&scored, ctx, None)?;
                if text.trim().is_empty() {
                    continue;
                }
                let heading = titles
                    .iter()
                    .find(|(k, _)| k == section)
                    .map_or_else(|| section.clone(), |(_, t)| t.clone());
                out.push(StoredPart {
                    section: Some(section.clone()),
                    heading,
                    text,
                });
            }
            Ok(out)
        });
        // Text that could not be neutralized is not kept, and neither is the copy of an
        // earlier export: it no longer says what the report says.
        let stored_parts = match neutral {
            Ok(parts) => parts,
            Err(e) => {
                if self.vault_ref()?.style_source(&id)?.is_some() {
                    self.delete_style_source(&id)?;
                }
                return Err(e);
            }
        };
        let total: u32 = stored_parts.iter().map(|p| words(&p.text)).sum();
        if total < FINAL_MIN_WORDS {
            if self.vault_ref()?.style_source(&id)?.is_some() {
                self.delete_style_source(&id)?;
            }
            return Ok(());
        }
        let (y, m, _) = crate::dates::today();
        // The analysis of an earlier copy described other text: it is read again when she asks.
        let stored = StoredSource {
            title: format!("{FINAL_TITLE} ({m}.{y})"),
            format: "app".to_owned(),
            parts: stored_parts,
            analysis: None,
            finished: true,
        };
        self.vault_mut()?.put_style_source(&id, &json(&stored)?)?;
        // Reports of one child count once: the same keyed hash an uploaded report of this
        // child carries, so an upload, a finished report and a later assessment of one child
        // are one child. A case without a child's name counts alone.
        let name = self
            .vault_ref()?
            .identities(case_id)?
            .into_iter()
            .find(|i| i.role == dv_domain::Role::Child)
            .and_then(|i| i.value.split_whitespace().next().map(normalize))
            .filter(|n| !n.is_empty());
        let child = match name {
            Some(n) => self.with_style_ctx(|_, hasher| Ok(hasher.token_hmac(&n)))?,
            None => final_key(self.vault_ref()?, case_id),
        };
        let mut children = past_children(self.vault_ref()?)?;
        children.insert(id.clone(), child);
        self.vault_mut()?
            .set_secret(CHILDREN_KEY, &json(&children)?)?;
        // The newest are kept; the oldest finished report gives way.
        let finished: Vec<String> = self
            .stored_sources()?
            .into_iter()
            .filter(|(_, _, s)| s.finished)
            .map(|(id, _, _)| id)
            .collect();
        if finished.len() > MAX_FINISHED {
            for old in finished.iter().take(finished.len() - MAX_FINISHED) {
                self.delete_style_source(old)?;
            }
        }
        self.remeasure_style()
    }

    /// A case erased for good no longer teaches the style model. Never blocks the erasure.
    pub(crate) fn forget_final_style(&mut self, case_id: &str) {
        let Ok(v) = self.vault_ref() else {
            return;
        };
        let key = final_key(v, case_id);
        // Its copy among her reports goes first (D-232), whatever becomes of the figures: the
        // row itself, and then the bookkeeping around it.
        let id = final_source_id(v, case_id);
        if let Ok(v) = self.vault_mut() {
            let _ = v.delete_style_source(&id);
        }
        let _ = self.delete_style_source(&id);
        let Ok(v) = self.vault_ref() else {
            return;
        };
        let Ok(mut local) = local_style(v) else {
            return;
        };
        if local.model.forget_final(&key) {
            if let (Ok(doc), Ok(v)) = (json(&local), self.vault_mut()) {
                let _ = v.set_secret(LOCAL_STYLE_KEY, &doc);
            }
        }
    }

    /// Forget what was learned from her edits and finished reports (the suggestions, the
    /// figures, the closeness record, and the copies of the reports she finished in the
    /// program, D-232). The reports she uploaded and her profile stay.
    pub fn forget_style_learning(&mut self) -> Result<(), CoreError> {
        let finished: Vec<String> = self
            .stored_sources()?
            .into_iter()
            .filter(|(_, _, s)| s.finished)
            .map(|(id, _, _)| id)
            .collect();
        for id in &finished {
            self.delete_style_source(id)?;
        }
        let mut local = local_style(self.vault_ref()?)?;
        local.model.forget_learning();
        local.draft_fit.clear();
        local.fit_months.clear();
        local.fit_sections.clear();
        let v = self.vault_mut()?;
        v.save_style_learning(&json(&Learning::default())?)?;
        v.set_secret(LOCAL_STYLE_KEY, &json(&local)?)?;
        v.record(
            AuditEvent::SettingsChanged,
            None,
            &serde_json::json!({ "key": "style_learning_forgotten" }),
        )?;
        Ok(())
    }

    /// Add a suggestion to the profile in use, as a new version (her click is the approval).
    pub fn accept_style_suggestion(&mut self, id: &str) -> Result<StyleProfileView, CoreError> {
        let mut learning = self.learning()?;
        let local = local_style(self.vault_ref()?)?;
        let not_found = || CoreError::NotFound("ההצעה".to_owned());
        let item = if let Some(key) = id.strip_prefix(SHAPE_ID) {
            let shape = local
                .shapes
                .iter()
                .find(|s| shape_key(s) == key)
                .ok_or_else(not_found)?;
            learning.dismissed_phrases.push(id.to_owned());
            (
                Some(shape.section.clone()),
                StyleKind::Rule,
                shape_rule(shape),
                StyleOrigin::Accepted,
                shape.reports,
            )
        } else if let Some(norm) = id.strip_prefix(FORMULA_ID) {
            let f = local
                .formulas
                .iter()
                .find(|f| f.norm == norm)
                .ok_or_else(not_found)?;
            learning.dismissed_phrases.push(id.to_owned());
            (
                f.section.clone(),
                StyleKind::Template,
                f.text.clone(),
                StyleOrigin::Accepted,
                f.reports,
            )
        } else if let Some(key) = id.strip_prefix(HABIT_ID) {
            let habit = dv_style::Habit::from_key(key).ok_or_else(not_found)?;
            learning
                .habits
                .find_mut(habit)
                .ok_or_else(not_found)?
                .accepted = true;
            (
                None,
                StyleKind::Rule,
                habit.rule().to_owned(),
                StyleOrigin::Edits,
                0,
            )
        } else if let Some(norm) = id.strip_prefix(PHRASE_ID) {
            let p = local
                .phrases
                .iter()
                .find(|p| p.norm == norm)
                .ok_or_else(not_found)?;
            learning.dismissed_phrases.push(p.norm.clone());
            (
                p.section.clone(),
                StyleKind::Phrase,
                p.text.clone(),
                StyleOrigin::Accepted,
                p.reports,
            )
        } else {
            let section = learning
                .suggestions()
                .into_iter()
                .find(|s| s.id == id)
                .and_then(|s| s.section);
            let pair = learning.find_mut(id).ok_or_else(not_found)?;
            pair.accepted = true;
            let (kind, text) = if pair.is_deletion() {
                (StyleKind::Avoid, format!("לא לכתוב «{}»", pair.from))
            } else {
                (
                    StyleKind::Rule,
                    format!("לכתוב «{}» ולא «{}»", pair.to, pair.from),
                )
            };
            (section, kind, text, StyleOrigin::Edits, 0)
        };
        let (section, kind, text, origin, support) = item;
        let mut stored = self
            .active_profile()?
            .unwrap_or_else(|| StoredProfile::new(StyleProfile::default()));
        stored.profile.items.push(StyleItem {
            id: dv_vault::crypto::random_id()?,
            section,
            kind,
            text,
            enabled: true,
            origin,
            support,
            pattern: None,
        });
        self.check_items(&mut stored.profile)?;
        let v = self.vault_mut()?;
        let (new_id, _) = v.add_style_profile("active", &json(&stored)?)?;
        v.save_style_learning(&json(&learning)?)?;
        let active = v
            .style_profiles()?
            .into_iter()
            .find(|p| p.id == new_id)
            .ok_or_else(|| CoreError::Internal("profile".to_owned()))?;
        Self::profile_view(active)
    }

    pub fn dismiss_style_suggestion(&mut self, id: &str) -> Result<(), CoreError> {
        let mut learning = self.learning()?;
        if id.starts_with(SHAPE_ID) || id.starts_with(FORMULA_ID) {
            learning.dismissed_phrases.push(id.to_owned());
        } else if let Some(key) = id.strip_prefix(HABIT_ID) {
            let not_found = || CoreError::NotFound("ההצעה".to_owned());
            let habit = dv_style::Habit::from_key(key).ok_or_else(not_found)?;
            learning
                .habits
                .find_mut(habit)
                .ok_or_else(not_found)?
                .dismissed = true;
        } else if let Some(norm) = id.strip_prefix(PHRASE_ID) {
            learning.dismissed_phrases.push(norm.to_owned());
        } else {
            learning
                .find_mut(id)
                .ok_or_else(|| CoreError::NotFound("ההצעה".to_owned()))?
                .dismissed = true;
        }
        self.vault_mut()?.save_style_learning(&json(&learning)?)?;
        Ok(())
    }
}

/// The title of a report she finished in the program, among her reports (D-232).
pub(super) const FINAL_TITLE: &str = "דוח שסיימת בתוכנה";
/// Fewer words of her own than this, and a finished report is not kept among her reports.
const FINAL_MIN_WORDS: u32 = 80;
/// How many finished reports are kept (the newest); uploads have their own limit.
const MAX_FINISHED: usize = 40;

/// Suggestion ids of her habits of editing start with this (D-233).
pub(super) const HABIT_ID: &str = "habit:";
/// Suggestion ids of phrases from her reports start with this.
pub(super) const PHRASE_ID: &str = "phrase:";
/// ...and of the openings and closings of her sections with this (the whole id is kept when
/// she answers, among the dismissed phrases).
pub(super) const SHAPE_ID: &str = "shape:";
/// ...and of her fixed wordings with this (kept whole when she answers, like a shape's).
pub(super) const FORMULA_ID: &str = "formula:";

/// The rule an accepted opening or closing of hers becomes.
pub(super) fn shape_rule(shape: &dv_style::Shape) -> String {
    let verb = match shape.place {
        dv_style::Place::Opening => "לפתוח",
        dv_style::Place::Closing => "לסיים",
    };
    format!("{verb} את הסעיף ב«{}…»", shape.text)
}

/// An item of an older profile that is in fact one she accepted from what was found on her
/// computer (stored then as learned from her reports): the same text as an accepted phrase,
/// fixed wording, opening or closing (C1).
pub(super) fn accepted_earlier(item: &StyleItem, learning: &Learning, local: &LocalStyle) -> bool {
    if item.origin != StyleOrigin::Reports {
        return false;
    }
    let answered = |id: &str| learning.dismissed_phrases.iter().any(|d| d == id);
    match item.kind {
        StyleKind::Phrase => local
            .phrases
            .iter()
            .any(|p| p.text == item.text && answered(&p.norm)),
        StyleKind::Template => local
            .formulas
            .iter()
            .any(|f| f.text == item.text && answered(&format!("{FORMULA_ID}{}", f.norm))),
        StyleKind::Rule => local.shapes.iter().any(|sh| {
            shape_rule(sh) == item.text && answered(&format!("{SHAPE_ID}{}", shape_key(sh)))
        }),
        _ => false,
    }
}

pub(super) fn shape_key(s: &dv_style::Shape) -> String {
    let place = match s.place {
        dv_style::Place::Opening => "opening",
        dv_style::Place::Closing => "closing",
    };
    format!("{place}:{}:{}", s.section, s.norm)
}

/// What to offer her: her usual edits, then phrases of her reports not yet in the profile.
pub(super) fn suggestions(
    learning: &Learning,
    local: &LocalStyle,
    active: Option<&StyleProfileView>,
) -> Vec<StyleSuggestion> {
    let mut out: Vec<StyleSuggestion> = learning
        .suggestions()
        .into_iter()
        .map(|s| StyleSuggestion {
            kind: if s.to.is_empty() {
                StyleSuggestionKind::Avoid
            } else {
                StyleSuggestionKind::Replace
            },
            id: s.id,
            from: s.from,
            to: s.to,
            count: s.count,
            confidence: s.confidence,
            section: s.section,
            of: s.exposed,
        })
        .collect();
    let in_profile: Vec<String> = active
        .map(|a| a.profile.items.iter().map(|i| normalize(&i.text)).collect())
        .unwrap_or_default();
    out.extend(
        local
            .phrases
            .iter()
            .filter(|p| !learning.dismissed_phrases.contains(&p.norm))
            .filter(|p| !in_profile.iter().any(|t| t.contains(&p.norm)))
            .map(|p| StyleSuggestion {
                id: format!("{PHRASE_ID}{}", p.norm),
                kind: StyleSuggestionKind::Phrase,
                from: p.text.clone(),
                to: String::new(),
                count: p.reports,
                confidence: p.share,
                section: p.section.clone(),
                of: 0,
            }),
    );
    out.extend(
        local
            .shapes
            .iter()
            .map(|sh| (format!("{SHAPE_ID}{}", shape_key(sh)), sh))
            .filter(|(id, _)| !learning.dismissed_phrases.contains(id))
            .filter(|(_, sh)| !in_profile.iter().any(|t| t.contains(&sh.norm)))
            .map(|(id, sh)| StyleSuggestion {
                id,
                kind: match sh.place {
                    dv_style::Place::Opening => StyleSuggestionKind::Opening,
                    dv_style::Place::Closing => StyleSuggestionKind::Closing,
                },
                from: sh.text.clone(),
                to: String::new(),
                count: sh.reports,
                confidence: sh.share,
                section: Some(sh.section.clone()),
                of: 0,
            }),
    );
    out.extend(
        local
            .formulas
            .iter()
            .map(|f| (format!("{FORMULA_ID}{}", f.norm), f))
            .filter(|(id, _)| !learning.dismissed_phrases.contains(id))
            .filter(|(_, f)| !in_profile.iter().any(|t| *t == normalize(&f.text)))
            .map(|(id, f)| StyleSuggestion {
                id,
                kind: StyleSuggestionKind::Formula,
                from: f.text.clone(),
                to: String::new(),
                count: f.reports,
                confidence: f.share,
                section: f.section.clone(),
                of: 0,
            }),
    );
    // D-233: what she does to the shape of a paragraph, each as the rule it would become.
    out.extend(
        learning
            .habits
            .suggestions()
            .into_iter()
            .map(|h| StyleSuggestion {
                id: format!("{HABIT_ID}{}", h.habit.key()),
                kind: StyleSuggestionKind::Habit,
                from: h.habit.rule().to_owned(),
                to: String::new(),
                count: h.hits,
                confidence: h.confidence,
                section: None,
                of: h.seen,
            }),
    );
    out
}
