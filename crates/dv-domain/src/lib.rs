//! Cases, identities, sections and the records that belong to a case.
//!
//! Pure data and rules: no I/O, no crypto. Every type that crosses the IPC boundary
//! derives [`ts_rs::TS`] so the UI gets the same shapes.

pub mod ados;
pub mod bank;
pub mod clinic;
pub mod compare;
pub mod completeness;
pub mod consistency;
pub mod dates;
pub mod dsm;
pub mod identity;
pub mod patterns;
pub mod polish;
pub mod prior;
pub mod raters;
pub mod records;
pub mod relative;
pub mod report;
pub mod routing;
pub mod scores;
pub mod summary;
pub mod synthesis;

pub use ados::{ados_items, ados_paragraphs, AdosChoice, AdosItem, AdosOption};
pub use bank::{
    bank_fixed_texts, bank_groups, bank_paragraphs, bank_sections, BankChoice, BankContext,
    BankGroup, BankItem, BankJoin, BankOption,
};
pub use compare::{compare, comparison_text, ComparisonRow};
pub use completeness::{check_completeness, CompletenessNote, ReportFacts};
pub use consistency::{check_age, check_gender, check_grade, check_recommendations};
pub use dsm::{
    check_dsm_outcome, check_dsm_severity, dsm_request, level_words, severity_request, DsmOutcome,
    DsmSeverity,
};
pub use identity::{
    assign_tag, FoundName, Identity, IdentityInput, IdentitySource, Role, PRACTITIONER_TAG,
};
pub use patterns::{pattern_keys, pattern_label, report_patterns, sheet_patterns, ScorePattern};
pub use polish::polish_notes;
pub use prior::{
    date_text, document_date, may_feed, only_prior, record_order, DocDate, MaterialSummary,
    PriorRecord, Setting, PRIOR_SECTION,
};
pub use raters::{comparison as rater_comparison, counterpart as rater_counterpart};
pub use records::{
    Age, Author, CaseInput, CaseMeta, CaseSummary, ChatMessage, ChatRole, Consent, DraftParagraph,
    DraftStatus, Folder, GrammaticalGender, InputKind, MaskEntry, NextSection, Transmission,
};
pub use relative::{
    check_critical_values, relative_sets, CriticalValue, RelativeBasis, RelativeSet,
};
pub use report::{
    report_title, subheading_of, subheadings, with_subheading, ReportPart, ReportSection,
    ReportStructure, SectionMode, DEFAULT_TEMPLATE, EMOTIONAL_TEMPLATE, EMOTIONAL_TITLE,
    INSTITUTE_TEMPLATE, SUBHEADING_MARK, TEMPLATES,
};
pub use routing::{passage_ranges, passages, Feed, Routing, SectionPassages, Suggestion};
pub use scores::{
    check_scores, check_scores_tagged, find_score_mentions, find_tagged_scores, format_sheet,
    format_sheet_beside, format_sheet_with, instruments, interpretation_cases, is_score_tag,
    key_scores, parse_score_tag, score_tag, sheet_bands, sheet_cases, sheet_habits, sheet_profiles,
    sheet_table, Instrument, ParentBand, ParentGroup, Rater, Relative, ScoreCases, ScoreEntry,
    ScoreMention, ScoreNoteKind, ScoreProfile, ScoreRow, ScoreSheet, SheetHabits, TaggedScore,
    Validity, GENERAL_CASE, VALIDITY_DOUBTFUL, VALIDITY_OK,
};
pub use summary::{body_scores, check_summary_scores, check_summary_scores_with};
pub use synthesis::{check_primary_axis, PrimaryAxis, PRIMARY_TEXTS};

#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("report structure is invalid: {0}")]
    ReportStructure(String),
    #[error("invalid value: {0}")]
    Invalid(String),
}
