//! Offline evaluation of local inline completion (Phase 0 of
//! the local inline-completion evaluation notes).
//!
//! The evaluator replays the source of real projects: at sampled positions it
//! hides what the author wrote after the cursor, asks each candidate source for
//! a suggestion, and scores that suggestion against the hidden text. It also
//! records the measurements the later phases are gated on: request latency,
//! complete-parse cost, how often a warm-up would have cached the current
//! file in time, and memory.
//!
//! Run it with `cargo run -p tua-core --features test-fixture --example
//! inline_eval`; the Make targets `inline-eval`, `inline-eval-smoke`, and
//! `inline-eval-external` wrap it.

pub mod backends;
pub mod dataset;
pub mod metrics;
pub mod ngram;
pub mod replay;
pub mod retrieval;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use self::backends::{
    Backend, BundledExactRetrieval, Candidate, CurrentFileCommonPrefix, CurrentFileRecall, Noop,
    Phase1, Phase1Config, Phase2Tuning, Phase2TuningConfig, Phase3Ngram, Phase3NgramFallback,
    Phase3NgramIncremental, Phase3TuningConfig, ProductionPhase1, ProductionRequest,
    ProjectExactRetrieval, RecallOptions, RecallVariant, Request, Semantic,
};
use self::dataset::{DuplicateReport, EvalFile, EvalProject, EvalSet, SetRole};
use self::metrics::{
    Breakdown, CurvePoint, DeterministicSummary, Outcome, Percentiles, Scored, Summary,
};
use self::retrieval::{
    EvalProjectRetrievalIndex, HoldoutMode, IndexState, RetrievalIndexReport, RetrievalScope,
};
use super::eligibility::{
    auto_close_suffix, cursor_context, is_identifier_char, lexical_region_at,
    strip_trailing_comment, suffix_allows_inline, word_before, CursorContext, LexicalRegion,
};
use crate::analysis::luau_definitions::{generate_project_definitions, project_luau_settings};
use crate::analysis::luau_project_config::{effective_luau_config, EffectiveLuauConfig};
use crate::analysis::luau_spike::{
    scan_authored_syntax, LuauDiagnosticOrigin, LuauDocumentSymbolKind, LuauEditorOperation,
    LuauQuery, LuauQueryDetails, LuauQueryResult, LuauRequireScanStatus, LuauStatus,
};
use crate::config::LoadedConfig;
use crate::{
    AnalysisHost, AnalysisSourceKind, InlineCompletionSource, PatternCorpusBatchEntry,
    ProjectLanguage, ProjectWorkspace, RetrievalLimits, SourcePosition,
};

const PRODUCTION_EVAL_CORPUS_GENERATION: u64 = 1;

/// Evaluator-only source order for the personal-history feasibility slate.
///
/// This deliberately names standalone sources instead of changing the
/// production fallback chain. The report first has to establish that choosing
/// among the candidate sources has useful headroom; the standalone prototypes
/// are intentionally not treated as production-safe.
const HISTORY_SLATE_BACKENDS: [&str; 4] = [
    "semantic",
    "current-file-prefix",
    "project-only-file-holdout-complete",
    "bundled-corpus",
];

/// Delays after the last keystroke at which a request fires: the inline
/// debounce during continuous typing, then the pauses the plan asks about.
pub const REQUEST_DELAYS_MS: [u64; 4] = [60, 150, 300, 1000];

#[derive(Clone, Debug)]
pub struct EvalOptions {
    /// Positions evaluated per file, evenly spaced from the first to the
    /// last; 0 evaluates all of them.
    pub max_positions_per_file: usize,
    /// Simulate VS Code's suggestion menu with real menu completion.
    pub simulate_menu: bool,
    /// Build and time a real warm-up of each scenario's document, for the
    /// cache hit rate and for the parsed facts semantic sources use.
    pub measure_warmup: bool,
    /// Timed parses of each file for the parse baseline, after one untimed
    /// warm-up parse.
    pub parse_repeats: usize,
    /// Parse time an inline request may spend, for the recommended byte cap.
    pub parse_budget_ms: f64,
    /// Bytes currently allocated, when the caller installs a counting
    /// allocator.
    pub allocated_bytes: Option<fn() -> usize>,
    /// Options for the standalone recall backends.
    pub recall: RecallOptions,
    /// The candidate Phase 1 configuration.
    pub phase1: Phase1Config,
    /// Keep one record per evaluated suggestion in the report.
    pub keep_records: bool,
    /// Real VS Code menu selections captured locally against frozen dataset
    /// files. Matching entries replace the synthetic menu state.
    pub menu_replay: Option<replay::MenuReplay>,
    /// Include Phase 2 exact project/corpus retrieval experiments. The
    /// combined candidate exercises the production host query against an
    /// adopted corpus; the standalone tier baselines remain evaluator-only.
    /// None of these backends affect Phase 1 gates.
    pub phase2_retrieval: bool,
    /// Frozen policy for the explicitly named Phase 2 tuning candidate.
    pub phase2_tuning: Phase2TuningConfig,
    /// Frozen tune-only policy for the statistical candidate.
    pub phase3_tuning: Phase3TuningConfig,
    /// Include the evaluator-only Phase 3 statistical experiment. This always
    /// implies Phase 2 retrieval so the fallback comparison has one baseline.
    pub phase3_ngram: bool,
}

impl Default for EvalOptions {
    fn default() -> Self {
        Self {
            max_positions_per_file: 40,
            simulate_menu: true,
            measure_warmup: true,
            parse_repeats: 5,
            parse_budget_ms: 4.0,
            allocated_bytes: None,
            recall: RecallOptions::default(),
            phase1: Phase1Config::default(),
            keep_records: false,
            menu_replay: None,
            phase2_retrieval: false,
            phase2_tuning: Phase2TuningConfig::pinned(),
            phase3_tuning: Phase3TuningConfig::pinned(),
            phase3_ngram: false,
        }
    }
}

/// How the document looks when the request fires.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scenario {
    /// New code at the end of a file: nothing after the cursor exists yet.
    Cut,
    /// Editing an existing file: the rest of the active line is withheld, and
    /// every other line is present.
    Edit,
    /// Like `Edit`, with the closers for the line's still-open brackets that
    /// an editor auto-inserts already after the cursor.
    AutoClose,
}

impl Scenario {
    fn label(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Edit => "edit",
            Self::AutoClose => "auto-close",
        }
    }
}

/// How much of the current token is typed at a position.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PrefixKind {
    /// After a whole token, such as `local` or `(`.
    TokenEnd,
    /// One, two, or three characters into a word.
    Partial1,
    Partial2,
    Partial3,
    /// One character short of the end of a word longer than four characters.
    PartialNear,
    /// After an internal run of whitespace, before the next token.
    Whitespace,
    /// A real editor position included from a menu-state replay.
    Captured,
}

impl PrefixKind {
    fn label(self) -> &'static str {
        match self {
            Self::TokenEnd => "token-end",
            Self::Partial1 => "partial-1",
            Self::Partial2 => "partial-2",
            Self::Partial3 => "partial-3",
            Self::PartialNear => "partial-near",
            Self::Whitespace => "whitespace",
            Self::Captured => "captured",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MenuState {
    Closed,
    Open,
}

/// One suggestion, kept when `keep_records` is set.
#[derive(Clone, Debug, Serialize)]
pub struct Record {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub language: &'static str,
    pub scenario: Scenario,
    pub menu: MenuState,
    pub context: &'static str,
    pub prefix: PrefixKind,
    pub document: &'static str,
    pub backend: &'static str,
    pub truth: String,
    pub candidate: Option<Candidate>,
    pub outcome: Option<Outcome>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct BackendReport {
    /// Requests where the author typed more on the line.
    pub overall: Summary,
    pub by_language: Breakdown,
    pub by_scenario: Breakdown,
    pub by_menu: Breakdown,
    pub by_context: Breakdown,
    pub by_prefix: Breakdown,
    /// Whether the document parsed when the request fired: `parses`,
    /// `invalid`, or `unknown` when no analysis was built.
    pub by_document: Breakdown,
    pub by_project: Breakdown,
    /// Per source, with every eligible request in the denominator.
    pub by_source: Breakdown,
    /// Exact-retrieval tier: current-file, same-directory, project, or bundled.
    pub by_tier: Breakdown,
    /// Project corpus availability: cold, partial, complete, or not-applicable.
    pub by_index_state: Breakdown,
    /// Unique original cursor positions that produced a suggestion, grouped
    /// by language. Cut, edit, auto-close, and menu variants count once.
    pub independent_suggestions_by_language: BTreeMap<String, usize>,
    /// Requests at the end of a line, where the right answer is no
    /// suggestion. Every suggestion here is wrong.
    pub abstain: Summary,
    pub precision_coverage: Vec<CurvePoint>,
}

/// Evaluator-only evidence for whether a history-backed ranker has anything
/// useful to choose between. "Oracle" knows the hidden continuation and
/// abstains when every candidate is wrong; it is a ceiling, not a shippable
/// ranker.
#[derive(Clone, Debug, Default, Serialize)]
pub struct CandidateSlateReport {
    pub backend_order: Vec<&'static str>,
    pub eligible_requests: usize,
    pub requests_with_candidates: usize,
    pub disagreement_requests: usize,
    pub disagreement_mixed_quality: usize,
    pub disagreement_all_correct: usize,
    pub disagreement_all_wrong: usize,
    pub mixed_quality_requests: usize,
    pub all_correct_requests: usize,
    pub all_wrong_requests: usize,
    pub independent_candidate_positions: usize,
    pub independent_disagreement_positions: usize,
    pub rankable_candidates: usize,
    pub structural_identity_failures: usize,
    pub distinct_structural_identities: usize,
    pub identities_seen_in_multiple_projects: usize,
    pub candidates_per_request: BTreeMap<usize, usize>,
    /// The existing production Phase 1 query, measured on the same requests.
    pub production_baseline: Summary,
    /// The first available candidate in `backend_order`, before any ranker.
    pub slate_first: Summary,
    pub oracle_best: Summary,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct WarmupReport {
    pub samples: usize,
    pub warm_ms: Percentiles,
    /// Fraction of requests whose current-file analysis would already be
    /// cached, keyed by the request delay in milliseconds.
    pub hit_rate_by_delay_ms: BTreeMap<u64, f64>,
    /// Fraction of warmed revisions whose cache entry had parsed declaration
    /// facts, from a clean or a recovered parse.
    pub parsed_facts_rate: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ParseReport {
    pub files: usize,
    pub bytes: usize,
    pub failed: usize,
    /// Every timed parse, not one per file.
    pub samples: usize,
    pub latency_ms: Percentiles,
    /// Latency by file size: `<4KiB`, `4-16KiB`, `16-64KiB`, `>=64KiB`.
    pub latency_ms_by_size: BTreeMap<String, Percentiles>,
    /// Bytes parsed per millisecond over files of at least 512 bytes, at the
    /// median sample and at the slowest 5% of samples.
    pub throughput_bytes_per_ms_p50: f64,
    pub throughput_bytes_per_ms_p5: f64,
    /// The largest document whose parse fits `parse_budget_ms` at the p5
    /// throughput with a 2x safety margin, capped at 256 KiB.
    pub recommended_max_bytes: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct MemoryReport {
    /// Live heap bytes before the project was loaded.
    pub before_load_bytes: usize,
    /// Added by setting the project's files.
    pub files_delta_bytes: usize,
    /// Rust allocations added by the first retained Luau project request.
    pub snapshot_delta_bytes: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct InlineValidationReport {
    /// `cold` means speculative inline syntax validation uses no answers from
    /// the retained semantic session used for warm-up and menu replay.
    pub cache_state: String,
    pub requests: usize,
    /// Requests refused before generation because the document exceeds the
    /// parse cap, so no candidate could ever pass validation.
    pub skipped_oversized: usize,
    pub cache_peek_hits: usize,
    pub cache_peek_misses: usize,
    pub candidate_attempts: usize,
    pub candidate_parses: usize,
    pub baseline_parses: usize,
    pub zero_parse_candidates: usize,
    pub one_parse_candidates: usize,
    pub two_parse_candidates: usize,
    pub edited_parse_sufficient: usize,
    pub candidates_returned: usize,
    pub returned_after_zero_parses: usize,
    pub returned_after_one_parse: usize,
    pub returned_after_two_parses: usize,
    pub parses_per_request: f64,
    pub parses_per_candidate_attempt: f64,
    pub edited_parse_sufficiency_rate: f64,
}

impl InlineValidationReport {
    fn add(&mut self, stats: &crate::AnalysisCacheStats) {
        self.requests += stats.inline_completion_requests;
        self.skipped_oversized += stats.inline_skipped_oversized;
        self.cache_peek_hits += stats.inline_cache_peek_hits;
        self.cache_peek_misses += stats.inline_cache_peek_misses;
        self.candidate_attempts += stats.inline_validation_attempts;
        self.candidate_parses += stats.inline_candidate_parses;
        self.baseline_parses += stats.inline_baseline_parses;
        self.edited_parse_sufficient += stats.inline_edited_parse_sufficient;
        self.candidates_returned += stats.inline_candidates_returned;
        self.returned_after_zero_parses += stats.inline_returned_after_zero_parses;
        self.returned_after_one_parse += stats.inline_returned_after_one_parse;
        self.returned_after_two_parses += stats.inline_returned_after_two_parses;
    }

    fn finish(&mut self) {
        self.zero_parse_candidates = self
            .candidate_attempts
            .saturating_sub(self.candidate_parses);
        self.two_parse_candidates = self.baseline_parses;
        self.one_parse_candidates = self.candidate_parses.saturating_sub(self.baseline_parses);
        self.parses_per_request =
            (self.candidate_parses + self.baseline_parses) as f64 / self.requests.max(1) as f64;
        self.parses_per_candidate_attempt = (self.candidate_parses + self.baseline_parses) as f64
            / self.candidate_attempts.max(1) as f64;
        self.edited_parse_sufficiency_rate =
            self.edited_parse_sufficient as f64 / self.candidate_parses.max(1) as f64;
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SetReport {
    pub name: String,
    pub role: Option<SetRole>,
    pub projects: usize,
    pub files_by_language: BTreeMap<String, usize>,
    /// Sampled positions with text left to predict.
    pub positions: usize,
    /// Sampled positions at the end of a line.
    pub abstain_positions: usize,
    pub ineligible_positions: usize,
    pub phase1: Phase1Config,
    /// Exploratory configuration used by the `phase1-prototype` backend.
    pub phase1_prototype: Phase1Config,
    /// Frozen policy used by the combined Phase 1 + project tuning candidate.
    pub phase2_tuning: Phase2TuningConfig,
    pub phase3_tuning: Phase3TuningConfig,
    pub backends: BTreeMap<String, BackendReport>,
    pub warmup_by_language: BTreeMap<String, WarmupReport>,
    pub parse_by_language: BTreeMap<String, ParseReport>,
    pub inline_validation: InlineValidationReport,
    pub memory: Vec<(String, MemoryReport)>,
    /// Phase 2 offline index construction and near-duplicate reports.
    pub retrieval_indexes: Vec<(String, RetrievalIndexReport)>,
    /// One-time bundled corpus initialization/access and retained bytes.
    pub bundled_corpus: Option<BundledCorpusReport>,
    /// Phase 3 evaluator-only model construction measurements.
    pub ngram_indexes: Vec<(String, ngram::NgramIndexReport)>,
    /// Present for Phase 2 tuning/smoke runs, where all standalone sources in
    /// the evaluator-only personal-history slate are available.
    pub candidate_slate: Option<CandidateSlateReport>,
    pub records: Vec<Record>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct BundledCorpusReport {
    pub approximate_bytes: usize,
    /// This is construction time on the process's first access and lookup
    /// time thereafter because the production corpus is held in a OnceLock.
    pub build_or_access_ms: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct EvalReport {
    pub duplicates: DuplicateReport,
    pub recall_options: Option<RecallOptions>,
    pub sets: Vec<SetReport>,
    pub menu_replay: Option<replay::MenuReplayReport>,
}

impl EvalReport {
    /// Timing-independent counts per set and backend, compared against the
    /// committed smoke expectations.
    pub fn deterministic(&self) -> BTreeMap<String, BTreeMap<String, DeterministicTotals>> {
        let counts = |breakdown: &Breakdown| {
            breakdown
                .iter()
                .map(|(key, summary)| (key.clone(), summary.deterministic()))
                .collect()
        };
        self.sets
            .iter()
            .map(|set| {
                let backends = set
                    .backends
                    .iter()
                    .map(|(name, report)| {
                        (
                            name.clone(),
                            DeterministicTotals {
                                overall: report.overall.deterministic(),
                                abstain: report.abstain.deterministic(),
                                by_language: counts(&report.by_language),
                                by_scenario: counts(&report.by_scenario),
                                by_prefix: counts(&report.by_prefix),
                            },
                        )
                    })
                    .collect();
                (set.name.clone(), backends)
            })
            .collect()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct DeterministicTotals {
    pub overall: DeterministicSummary,
    pub abstain: DeterministicSummary,
    pub by_language: BTreeMap<String, DeterministicSummary>,
    pub by_scenario: BTreeMap<String, DeterministicSummary>,
    pub by_prefix: BTreeMap<String, DeterministicSummary>,
}

pub fn evaluate(
    sets: &[EvalSet],
    duplicates: DuplicateReport,
    options: &EvalOptions,
) -> EvalReport {
    assert!(
        !options.phase2_retrieval
            || sets
                .iter()
                .all(|set| matches!(set.role, SetRole::Tune | SetRole::Smoke)),
        "Phase 2 retrieval accepts only manifest tune or smoke sets"
    );
    assert!(
        !options.phase3_ngram
            || sets
                .iter()
                .all(|set| matches!(set.role, SetRole::Tune | SetRole::Smoke)),
        "Phase 3 n-grams accept only manifest tune or smoke sets"
    );
    let mut backends: Vec<Box<dyn Backend>> = vec![
        Box::new(Noop),
        Box::new(Semantic),
        Box::new(CurrentFileRecall {
            options: options.recall,
        }),
        Box::new(CurrentFileCommonPrefix {
            recall: CurrentFileRecall {
                options: options.recall,
            },
        }),
        Box::new(Phase1 {
            config: options.phase1.clone(),
        }),
        Box::new(ProductionPhase1 {
            semantic: true,
            current_file: true,
        }),
    ];
    if options.phase2_retrieval {
        for scope in [
            RetrievalScope::Combined,
            RetrievalScope::SameDirectory,
            RetrievalScope::Project,
        ] {
            for holdout in [HoldoutMode::TargetFile, HoldoutMode::TargetLine] {
                for state in [IndexState::Cold, IndexState::Partial, IndexState::Complete] {
                    backends.push(Box::new(ProjectExactRetrieval {
                        holdout,
                        state,
                        scope,
                    }));
                }
            }
        }
        backends.push(Box::new(BundledExactRetrieval));
        backends.push(Box::new(Phase2Tuning {
            config: options.phase2_tuning.clone(),
        }));
    }
    if options.phase3_ngram {
        backends.push(Box::new(Phase3Ngram { config: None }));
        backends.push(Box::new(Phase3Ngram {
            config: Some(options.phase3_tuning.clone()),
        }));
        backends.push(Box::new(Phase3NgramIncremental {
            phase2: options.phase2_tuning.clone(),
            ngram: options.phase3_tuning.clone(),
        }));
        backends.push(Box::new(Phase3NgramFallback {
            phase2: options.phase2_tuning.clone(),
            ngram: options.phase3_tuning.clone(),
        }));
    }

    let reports = sets
        .iter()
        .map(|set| evaluate_set(set, &backends, options))
        .collect();
    EvalReport {
        duplicates,
        recall_options: Some(options.recall),
        sets: reports,
        menu_replay: options.menu_replay.as_ref().map(replay::MenuReplay::report),
    }
}

#[derive(Default)]
struct BackendAccumulator {
    overall: Summary,
    by_language: Breakdown,
    by_scenario: Breakdown,
    by_menu: Breakdown,
    by_context: Breakdown,
    by_prefix: Breakdown,
    by_document: Breakdown,
    by_project: Breakdown,
    by_source: Breakdown,
    by_tier: Breakdown,
    by_index_state: Breakdown,
    abstain: Summary,
    scored: Vec<Scored>,
    independent_suggestions: BTreeMap<String, BTreeSet<(String, String, usize)>>,
}

#[derive(Default)]
struct CandidateSlateAccumulator {
    eligible_requests: usize,
    requests_with_candidates: usize,
    disagreement_requests: usize,
    disagreement_mixed_quality: usize,
    disagreement_all_correct: usize,
    disagreement_all_wrong: usize,
    mixed_quality_requests: usize,
    all_correct_requests: usize,
    all_wrong_requests: usize,
    candidates_per_request: BTreeMap<usize, usize>,
    production_baseline: Summary,
    slate_first: Summary,
    oracle_best: Summary,
    independent_candidate_positions: BTreeSet<(String, String, usize)>,
    independent_disagreement_positions: BTreeSet<(String, String, usize)>,
    rankable_candidates: usize,
    structural_identity_failures: usize,
    identity_projects: BTreeMap<super::identity::StructuralPatternKey, BTreeSet<String>>,
}

impl CandidateSlateAccumulator {
    fn add(
        &mut self,
        keys: &Keys<'_>,
        document: &str,
        offset: usize,
        production_baseline: Option<Outcome>,
        mut candidates: Vec<(Candidate, Outcome)>,
    ) {
        if keys.abstain {
            return;
        }
        self.eligible_requests += 1;

        // Backends often rediscover the same edit. A ranker has no choice to
        // make between identical text, so preserve source priority and count
        // the edit only once.
        let mut seen = BTreeSet::new();
        candidates
            .retain(|(candidate, _)| seen.insert((candidate.text.clone(), candidate.is_snippet)));

        for (candidate, _) in &candidates {
            let source = match candidate.source {
                "current-file" | "current-file-prefix" => Some(InlineCompletionSource::CurrentFile),
                "project" | "project-exact" | "project-common-prefix" => {
                    Some(InlineCompletionSource::Project)
                }
                "project-ngram" => Some(InlineCompletionSource::ProjectStatistical),
                "corpus" | "bundled-corpus" => Some(InlineCompletionSource::Corpus),
                _ => None,
            };
            let Some(source) = source else {
                continue;
            };
            self.rankable_candidates += 1;
            if let Some(identity) =
                super::identity::structural_pattern_key(source, document, offset, &candidate.text)
            {
                debug_assert!(!identity.canonical_bytes().is_empty());
                self.identity_projects
                    .entry(identity)
                    .or_default()
                    .insert(keys.project.to_owned());
            } else {
                self.structural_identity_failures += 1;
            }
        }

        let count = candidates.len();
        *self.candidates_per_request.entry(count).or_default() += 1;
        self.production_baseline.add(production_baseline, 0);
        self.slate_first
            .add(candidates.first().map(|(_, outcome)| *outcome), 0);

        let oracle = candidates
            .iter()
            .map(|(_, outcome)| *outcome)
            .filter(|outcome| outcome.correct_prefix)
            .max_by_key(|outcome| (outcome.chars_saved, outcome.exact));
        self.oracle_best.add(oracle, 0);

        if candidates.is_empty() {
            return;
        }
        self.requests_with_candidates += 1;
        let position = (
            keys.project.to_owned(),
            keys.file.to_owned(),
            keys.original_offset,
        );
        self.independent_candidate_positions
            .insert(position.clone());

        let correct = candidates
            .iter()
            .filter(|(_, outcome)| outcome.correct_prefix)
            .count();
        if correct == 0 {
            self.all_wrong_requests += 1;
        } else if correct == count {
            self.all_correct_requests += 1;
        } else {
            self.mixed_quality_requests += 1;
        }
        if count > 1 {
            self.disagreement_requests += 1;
            if correct == 0 {
                self.disagreement_all_wrong += 1;
            } else if correct == count {
                self.disagreement_all_correct += 1;
            } else {
                self.disagreement_mixed_quality += 1;
            }
            self.independent_disagreement_positions.insert(position);
        }
    }

    fn finish(self) -> CandidateSlateReport {
        let identities_seen_in_multiple_projects = self
            .identity_projects
            .values()
            .filter(|projects| projects.len() > 1)
            .count();
        CandidateSlateReport {
            backend_order: HISTORY_SLATE_BACKENDS.to_vec(),
            eligible_requests: self.eligible_requests,
            requests_with_candidates: self.requests_with_candidates,
            disagreement_requests: self.disagreement_requests,
            disagreement_mixed_quality: self.disagreement_mixed_quality,
            disagreement_all_correct: self.disagreement_all_correct,
            disagreement_all_wrong: self.disagreement_all_wrong,
            mixed_quality_requests: self.mixed_quality_requests,
            all_correct_requests: self.all_correct_requests,
            all_wrong_requests: self.all_wrong_requests,
            independent_candidate_positions: self.independent_candidate_positions.len(),
            independent_disagreement_positions: self.independent_disagreement_positions.len(),
            rankable_candidates: self.rankable_candidates,
            structural_identity_failures: self.structural_identity_failures,
            distinct_structural_identities: self.identity_projects.len(),
            identities_seen_in_multiple_projects,
            candidates_per_request: self.candidates_per_request,
            production_baseline: self.production_baseline.finish(),
            slate_first: self.slate_first.finish(),
            oracle_best: self.oracle_best.finish(),
        }
    }
}

impl BackendAccumulator {
    fn add(
        &mut self,
        keys: &Keys<'_>,
        candidate: Option<&Candidate>,
        outcome: Option<Outcome>,
        latency_ns: u64,
        index_state: &'static str,
    ) {
        if keys.abstain {
            self.abstain.add(outcome, latency_ns);
            return;
        }
        self.overall.add(outcome, latency_ns);
        for (breakdown, key) in [
            (&mut self.by_language, keys.language),
            (&mut self.by_scenario, keys.scenario),
            (&mut self.by_menu, keys.menu),
            (&mut self.by_context, keys.context),
            (&mut self.by_prefix, keys.prefix),
            (&mut self.by_document, keys.document),
            (&mut self.by_project, keys.project),
            (&mut self.by_index_state, index_state),
        ] {
            breakdown
                .entry(key.to_owned())
                .or_default()
                .add(outcome, latency_ns);
        }
        if let (Some(candidate), Some(outcome)) = (candidate, outcome) {
            self.independent_suggestions
                .entry(keys.language.to_owned())
                .or_default()
                .insert((
                    keys.project.to_owned(),
                    keys.file.to_owned(),
                    keys.original_offset,
                ));
            self.by_source
                .entry(candidate.source.to_owned())
                .or_default()
                .add_suggestion(outcome);
            if let Some(tier) = candidate.tier {
                self.by_tier
                    .entry(tier.to_owned())
                    .or_default()
                    .add_suggestion(outcome);
            }
            self.scored.push(Scored {
                score: candidate.score,
                exact: outcome.exact,
                correct_prefix: outcome.correct_prefix,
            });
        }
    }

    fn finish(self) -> BackendReport {
        let eligible = self.overall.eligible;
        let finish = |breakdown: Breakdown| {
            breakdown
                .into_iter()
                .map(|(key, summary)| (key, summary.finish()))
                .collect()
        };
        BackendReport {
            precision_coverage: metrics::precision_coverage_curve(&self.scored, eligible),
            overall: self.overall.finish(),
            by_language: finish(self.by_language),
            by_scenario: finish(self.by_scenario),
            by_menu: finish(self.by_menu),
            by_context: finish(self.by_context),
            by_prefix: finish(self.by_prefix),
            by_document: finish(self.by_document),
            by_project: finish(self.by_project),
            by_source: self
                .by_source
                .into_iter()
                .map(|(key, summary)| (key, summary.rebase(eligible).finish()))
                .collect(),
            by_tier: self
                .by_tier
                .into_iter()
                .map(|(key, summary)| (key, summary.rebase(eligible).finish()))
                .collect(),
            by_index_state: finish(self.by_index_state),
            independent_suggestions_by_language: self
                .independent_suggestions
                .into_iter()
                .map(|(language, positions)| (language, positions.len()))
                .collect(),
            abstain: self.abstain.finish(),
        }
    }
}

struct Keys<'a> {
    abstain: bool,
    language: &'a str,
    scenario: &'a str,
    menu: &'a str,
    context: &'a str,
    prefix: &'a str,
    document: &'a str,
    project: &'a str,
    file: &'a str,
    original_offset: usize,
}

#[derive(Default)]
struct WarmupAccumulator {
    durations_ns: Vec<u64>,
    with_facts: usize,
}

fn evaluate_set(set: &EvalSet, backends: &[Box<dyn Backend>], options: &EvalOptions) -> SetReport {
    let mut report = SetReport {
        name: set.name.clone(),
        role: Some(set.role),
        projects: set.projects.len(),
        phase1: Phase1Config::production(),
        phase1_prototype: options.phase1.clone(),
        phase2_tuning: options.phase2_tuning.clone(),
        phase3_tuning: options.phase3_tuning.clone(),
        ..SetReport::default()
    };
    report.inline_validation.cache_state = "cold".to_owned();
    if options.phase2_retrieval {
        let started = Instant::now();
        let corpus = super::corpus::bundled_corpus();
        report.bundled_corpus = Some(BundledCorpusReport {
            approximate_bytes: corpus.approximate_bytes(),
            build_or_access_ms: started.elapsed().as_secs_f64() * 1000.0,
        });
    }
    let mut accumulators = backends
        .iter()
        .map(|_| BackendAccumulator::default())
        .collect::<Vec<_>>();
    let mut candidate_slate = options
        .phase2_retrieval
        .then(CandidateSlateAccumulator::default);
    let mut warmups = BTreeMap::<&'static str, WarmupAccumulator>::new();
    let mut parse_samples = BTreeMap::<&'static str, Vec<(usize, Option<Vec<u64>>)>>::new();

    for project in &set.projects {
        for file in &project.files {
            *report
                .files_by_language
                .entry(file.language().to_owned())
                .or_default() += 1;
            parse_samples.entry(file.language()).or_default().push((
                file.source.len(),
                measure_parse(file, options.parse_repeats),
            ));
        }

        let luau = EvalLuauProject::load(project);
        let (mut host, memory) = load_host(project, &luau, options);
        if options.phase2_retrieval || options.phase3_ngram {
            host.set_project_pattern_eligibility_generation(PRODUCTION_EVAL_CORPUS_GENERATION);
            refresh_production_project_corpus(&mut host, &project.model, &project.files);
        }
        report.memory.push((project.name.clone(), memory));
        let retrieval_index = options.phase2_retrieval.then(|| {
            let (index, index_report) = EvalProjectRetrievalIndex::build(project);
            report
                .retrieval_indexes
                .push((project.name.clone(), index_report));
            index
        });
        let ngram_index = options.phase3_ngram.then(|| {
            let retrieval_index = retrieval_index
                .as_ref()
                .expect("Phase 3 requires the Phase 2 leakage-safe retrieval index");
            let (index, index_report) = ngram::EvalNgramIndex::build(project, retrieval_index);
            report
                .ngram_indexes
                .push((project.name.clone(), index_report));
            index
        });

        for file in &project.files {
            evaluate_file(
                &mut host,
                &luau,
                project,
                file,
                backends,
                options,
                &mut accumulators,
                &mut warmups,
                &mut report,
                candidate_slate.as_mut(),
                retrieval_index.as_ref(),
                ngram_index.as_ref(),
            );
            if options.phase2_retrieval || options.phase3_ngram {
                // `evaluate_file` closes its temporary document overlay. That
                // assigns the on-disk source a fresh VFS version, so refresh
                // this one table before a later target queries it. Real LSP
                // indexing does the same work asynchronously after an edit.
                refresh_production_project_corpus(
                    &mut host,
                    &project.model,
                    std::slice::from_ref(file),
                );
            }
        }
        report.inline_validation.add(&host.cache_stats());
    }

    report.backends = backends
        .iter()
        .zip(accumulators)
        .map(|(backend, accumulator)| (backend.name().to_owned(), accumulator.finish()))
        .collect();
    report.candidate_slate = candidate_slate.map(CandidateSlateAccumulator::finish);
    report.warmup_by_language = warmups
        .into_iter()
        .map(|(language, mut warmup)| {
            let samples = warmup.durations_ns.len();
            let hit_rate_by_delay_ms = REQUEST_DELAYS_MS
                .iter()
                .map(|delay| {
                    let limit = delay * 1_000_000;
                    let hits = warmup
                        .durations_ns
                        .iter()
                        .filter(|duration| **duration <= limit)
                        .count();
                    (*delay, hits as f64 / samples.max(1) as f64)
                })
                .collect();
            (
                language.to_owned(),
                WarmupReport {
                    samples,
                    warm_ms: Percentiles::of_ms_from_ns(&mut warmup.durations_ns),
                    hit_rate_by_delay_ms,
                    parsed_facts_rate: warmup.with_facts as f64 / samples.max(1) as f64,
                },
            )
        })
        .collect();
    report.parse_by_language = parse_samples
        .into_iter()
        .map(|(language, samples)| {
            (
                language.to_owned(),
                parse_report(samples, options.parse_budget_ms),
            )
        })
        .collect();
    report.inline_validation.finish();

    report
}

fn refresh_production_project_corpus(
    host: &mut AnalysisHost,
    model: &crate::ProjectModel,
    files: &[EvalFile],
) {
    let entries = files
        .iter()
        .filter_map(|file| {
            host.prepare_project_pattern_file(&file.path).map(|input| {
                PatternCorpusBatchEntry::File(input.build(model, RetrievalLimits::default()))
            })
        })
        .collect::<Vec<_>>();
    let result = host.adopt_project_pattern_batch(PRODUCTION_EVAL_CORPUS_GENERATION, entries);
    assert!(
        !result.generation_rejected && !result.lineage_rejected && result.stale == 0,
        "the production evaluator corpus must adopt every current input"
    );
}

struct EvalLuauProject {
    workspace: ProjectWorkspace,
    definitions: String,
    effective: EffectiveLuauConfig,
}

impl EvalLuauProject {
    fn load(project: &EvalProject) -> Self {
        let workspace = project
            .model
            .primary_workspace()
            .filter(|workspace| workspace.config_found() && workspace.config() == &project.config)
            .cloned()
            .unwrap_or_else(|| {
                let root = project
                    .source_roots
                    .first()
                    .map(|path| path.as_path())
                    .or_else(|| project.files.first()?.path.parent())
                    .unwrap_or(Path::new("."));
                ProjectWorkspace::from_loaded(
                    root,
                    LoadedConfig {
                        path: root.join(crate::CONFIG_FILE),
                        config: crate::ProjectConfig {
                            language: ProjectLanguage::Luau,
                            source: ".".into(),
                            ..project.config.clone()
                        },
                        found: false,
                    },
                )
            });
        let config = workspace.config();
        let paths = project
            .files
            .iter()
            .map(|file| file.path.clone())
            .collect::<Vec<_>>();
        let result = workspace
            .luau_config_sources(&paths, &BTreeMap::new())
            .map_err(|error| error.message)
            .and_then(|sources| {
                effective_luau_config(&workspace, &sources, &paths, &project_luau_settings(config))
                    .map_err(|error| error.to_string())
            });
        let effective = result.unwrap_or_else(|error| panic!("{}: {error}", project.name));
        let definitions = generate_project_definitions(config)
            .unwrap_or_else(|error| panic!("{}: {error}", project.name));
        Self {
            workspace,
            definitions,
            effective,
        }
    }

    fn analyze(
        &self,
        host: &AnalysisHost,
        path: &Path,
        queries: &[LuauQuery],
    ) -> Option<crate::analysis::luau_spike::LuauAnalysis> {
        host.luau_editor_cursor_analysis(
            &self.workspace,
            path,
            queries,
            &self.definitions,
            &self.effective,
            None,
        )
        .ok()
        .map(|project| project.analysis)
    }
}

fn load_host(
    project: &EvalProject,
    luau: &EvalLuauProject,
    options: &EvalOptions,
) -> (AnalysisHost, MemoryReport) {
    let allocated = || options.allocated_bytes.map_or(0, |current| current());
    let before_load_bytes = allocated();
    let mut host = source_host(project, &luau.workspace);
    let after_files_bytes = allocated();
    let main = luau.workspace.configured_main_source_path();
    let entry = project
        .files
        .iter()
        .find(|file| file.path == main)
        .or(project.files.first());
    if let Some(entry) = entry {
        luau.analyze(&host, &entry.path, &[]);
    }
    let after_snapshot_bytes = allocated();
    // Phase 3's combined backend compares against the exact Phase 2 source,
    // so evaluator runs need both tables. Production can enable statistical
    // completion alone and then omits the exact-continuation table entirely.
    host.set_inline_project_enabled(options.phase2_retrieval || options.phase3_ngram);
    host.set_inline_statistical_enabled(options.phase3_ngram);
    (
        host,
        MemoryReport {
            before_load_bytes,
            files_delta_bytes: after_files_bytes.saturating_sub(before_load_bytes),
            snapshot_delta_bytes: after_snapshot_bytes.saturating_sub(after_files_bytes),
        },
    )
}

fn source_host(project: &EvalProject, workspace: &ProjectWorkspace) -> AnalysisHost {
    let mut host = AnalysisHost::with_config(workspace.config().clone());
    host.set_source_roots(project.source_roots.iter().cloned());
    host.set_output_roots(project.output_roots.iter().cloned());
    host.set_asset_roots(project.asset_roots.iter().cloned());
    host.set_module_path_workspaces([workspace.module_path_workspace()]);
    for file in &project.files {
        host.set_file_with_kind(&file.path, file.source.clone(), file.kind);
    }
    host
}

/// A position in a file, with the text the author wrote after it.
#[derive(Clone, Copy, Debug)]
struct Position {
    offset: usize,
    line_index: usize,
    line_start: usize,
    line_end: usize,
    prefix: PrefixKind,
}

/// What a request in one scenario can know, from the analysis built for that
/// scenario's own document.
#[derive(Default)]
struct DocumentFacts {
    declared_callbacks: Option<BTreeSet<String>>,
    parses: Option<bool>,
    selected: Option<MenuSelection>,
    menu_replayed: bool,
}

#[derive(Clone)]
struct MenuSelection {
    text: String,
    typed_prefix: String,
}

impl DocumentFacts {
    fn document_label(&self) -> &'static str {
        match self.parses {
            Some(true) => "parses",
            Some(false) => "invalid",
            None => "unknown",
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_file(
    host: &mut AnalysisHost,
    luau: &EvalLuauProject,
    project: &EvalProject,
    file: &EvalFile,
    backends: &[Box<dyn Backend>],
    options: &EvalOptions,
    accumulators: &mut [BackendAccumulator],
    warmups: &mut BTreeMap<&'static str, WarmupAccumulator>,
    report: &mut SetReport,
    mut candidate_slate: Option<&mut CandidateSlateAccumulator>,
    retrieval_index: Option<&EvalProjectRetrievalIndex>,
    ngram_index: Option<&ngram::EvalNgramIndex>,
) {
    let source = file.source.replace("\r\n", "\n");
    let (mut positions, ineligible) = sample_positions(&source, options.max_positions_per_file);
    if let Some(replay) = &options.menu_replay {
        add_replay_positions(&mut positions, &source, &file.path, replay);
    }
    report.ineligible_positions += ineligible;
    let include_ecs = project.config.ecs.enabled;
    let file_label = dataset::display_name(&file.path);
    let analyze = options.measure_warmup
        || options.simulate_menu
        || options.menu_replay.is_some()
        || options.phase2_retrieval;

    for position in &positions {
        let remainder = &source[position.offset..position.line_end];
        let truth = strip_trailing_comment(remainder);
        let abstain = truth.is_empty();
        if abstain {
            report.abstain_positions += 1;
        } else {
            report.positions += 1;
        }
        let after_line = &source[position.line_end..];
        let prefix = &source[..position.offset];
        let column = source[position.line_start..position.offset].chars().count() + 1;
        let source_position = SourcePosition {
            line: position.line_index + 1,
            column,
        };
        let Some(context) = cursor_context(prefix, position.offset) else {
            continue;
        };

        let closers = auto_close_suffix(&source[position.line_start..position.offset]);
        let mut scenarios = vec![
            (Scenario::Cut, prefix.to_owned(), String::new(), truth),
            (
                Scenario::Edit,
                format!("{prefix}{after_line}"),
                String::new(),
                truth,
            ),
        ];
        // The editor already shows the closers, so the author's line must end
        // with them for the hidden text to be what remains to type.
        if !closers.is_empty() && truth.ends_with(closers.as_str()) {
            let expected = truth[..truth.len() - closers.len()].trim_end();
            if !expected.is_empty() {
                scenarios.push((
                    Scenario::AutoClose,
                    format!("{prefix}{closers}{after_line}"),
                    closers.clone(),
                    expected,
                ));
            }
        }

        for (scenario, document, suffix, expected) in scenarios {
            if !suffix_allows_inline(&suffix) {
                continue;
            }
            // The production backend must always observe this scenario's
            // source, even when menu and warm-up measurement are disabled.
            host.open_document_with_kind(&file.path, document.clone(), file.kind);
            if options.phase3_ngram {
                // A completed target file from the initial project snapshot is
                // future information during forward typing. Production can
                // answer safely without it by binding bare identifiers from
                // the changed source as slots, so evaluate that cold path.
                host.forget_inline_statistical_scope(&file.path);
            }
            let facts = if analyze {
                document_facts(
                    host,
                    luau,
                    file,
                    &document,
                    source_position,
                    position.offset,
                    context,
                    options,
                    // Time the warm-up once per position, on the edited file.
                    (options.measure_warmup && scenario == Scenario::Edit)
                        .then(|| warmups.entry(file.language()).or_default()),
                )
            } else {
                DocumentFacts::default()
            };
            let menu = if facts.selected.is_some() {
                MenuState::Open
            } else {
                MenuState::Closed
            };
            let request = Request {
                document: &document,
                offset: position.offset,
                line_index: position.line_index,
                context,
                declared_callbacks: facts.declared_callbacks.as_ref(),
                include_ecs,
                path: &file.path,
                language: file.language(),
                retrieval_index,
                ngram_index,
                allow_target_file_other_lines: scenario != Scenario::Cut,
            };
            let keys = Keys {
                abstain,
                language: file.language(),
                scenario: scenario.label(),
                menu: match (facts.menu_replayed, menu) {
                    (false, MenuState::Closed) => "closed",
                    (false, MenuState::Open) => "open",
                    (true, MenuState::Closed) => "replay-closed",
                    (true, MenuState::Open) => "replay-open",
                },
                context: context.label(),
                prefix: position.prefix.label(),
                document: facts.document_label(),
                project: &project.name,
                file: &file_label,
                original_offset: position.offset,
            };

            let mut slate_candidates = Vec::new();
            let mut production_baseline = None;
            for (backend, accumulator) in backends.iter().zip(accumulators.iter_mut()) {
                let started = Instant::now();
                let raw = backend.suggest_with_host(
                    &request,
                    &ProductionRequest {
                        host,
                        path: &file.path,
                        position: source_position,
                    },
                );
                let latency_ns = started.elapsed().as_nanos() as u64;
                let candidate = raw
                    .and_then(|candidate| agree_with_suffix(candidate, &suffix))
                    .and_then(|candidate| {
                        extends_selection(
                            candidate,
                            facts.selected.as_ref(),
                            &document,
                            position.offset,
                        )
                    });
                let outcome = candidate.as_ref().map(|candidate| {
                    metrics::score(&candidate.text, candidate.is_snippet, expected)
                });
                if HISTORY_SLATE_BACKENDS.contains(&backend.name()) {
                    if let (Some(candidate), Some(outcome)) = (&candidate, outcome) {
                        slate_candidates.push((candidate.clone(), outcome));
                    }
                }
                if backend.name() == "phase1" {
                    production_baseline = outcome;
                }
                accumulator.add(
                    &keys,
                    candidate.as_ref(),
                    outcome,
                    latency_ns,
                    backend.index_state(),
                );
                if options.keep_records && candidate.is_some() {
                    report.records.push(Record {
                        file: file_label.clone(),
                        line: position.line_index + 1,
                        column,
                        language: file.language(),
                        scenario,
                        menu,
                        context: context.label(),
                        prefix: position.prefix,
                        document: facts.document_label(),
                        backend: backend.name(),
                        truth: expected.to_owned(),
                        candidate,
                        outcome,
                    });
                }
            }
            if let Some(slate) = candidate_slate.as_deref_mut() {
                slate.add(
                    &keys,
                    request.document,
                    request.offset,
                    production_baseline,
                    slate_candidates,
                );
            }
        }
    }

    host.close_document(&file.path);
}

/// Warm the current source and read its syntax, callbacks and simulated menu.
#[allow(clippy::too_many_arguments)]
fn document_facts(
    host: &AnalysisHost,
    luau: &EvalLuauProject,
    file: &EvalFile,
    document: &str,
    position: SourcePosition,
    offset: usize,
    context: CursorContext,
    options: &EvalOptions,
    warmup: Option<&mut WarmupAccumulator>,
) -> DocumentFacts {
    // The retained session supplies the same current dependency facts that
    // the editor uses. Speculative validation still parses each candidate.
    let started = Instant::now();
    let analysis = luau.analyze(
        host,
        &file.path,
        &[LuauQuery {
            id: "symbols".to_owned(),
            position: SourcePosition { line: 1, column: 1 },
            complete: false,
            operation: Some(LuauEditorOperation::DocumentSymbols),
            options: None,
        }],
    );
    let parses = if file.kind == AnalysisSourceKind::Lua {
        // Stock LuaJIT files can contain syntax outside the Luau grammar.
        Some(parse_source(file, document.to_owned()))
    } else {
        analysis.as_ref().and_then(|analysis| {
            let has_syntax_error = analysis.diagnostics.iter().any(|diagnostic| {
                diagnostic.module == file.path && diagnostic.origin == LuauDiagnosticOrigin::Syntax
            });
            if has_syntax_error {
                Some(false)
            } else {
                (analysis.status == LuauStatus::Checked).then_some(true)
            }
        })
    };
    let elapsed = started.elapsed().as_nanos() as u64;
    let declared_callbacks = analysis.as_ref().and_then(|analysis| {
        let Some(LuauQueryDetails::DocumentSymbols { symbols }) =
            analysis.queries.first()?.details.as_ref()
        else {
            return None;
        };
        Some(
            symbols
                .iter()
                .filter(|symbol| symbol.kind == LuauDocumentSymbolKind::Function)
                .filter_map(|symbol| symbol.name.strip_prefix("love."))
                .filter(|label| crate::love_callback::item(label).is_some())
                .map(str::to_owned)
                .collect(),
        )
    });
    if let Some(warmup) = warmup {
        warmup.durations_ns.push(elapsed);
        warmup.with_facts += usize::from(declared_callbacks.is_some());
    }
    let replay = options
        .menu_replay
        .as_ref()
        .and_then(|replay| replay.get(&file.path, document, position));
    let menu_replayed = replay.is_some();
    let selected = replay.map_or_else(
        || {
            (options.simulate_menu && context.menu_may_be_open())
                .then(|| menu_selection(host, luau, &file.path, position, document, offset))
                .flatten()
                .map(|text| MenuSelection {
                    text,
                    typed_prefix: word_before(document, offset).to_owned(),
                })
        },
        |state| {
            if state.menu_open {
                state
                    .selected_text
                    .zip(state.selected_prefix)
                    .map(|(text, typed_prefix)| MenuSelection { text, typed_prefix })
            } else {
                None
            }
        },
    );

    DocumentFacts {
        parses,
        declared_callbacks,
        selected,
        menu_replayed,
    }
}

/// Positions a user plausibly pauses at, on code lines outside strings,
/// comments, and leading indentation:
///
/// - after each whole token, including the end of the line;
/// - after internal whitespace, before the following token;
/// - inside each word of two or more characters, after its first one, two,
///   and three characters and one character before its end.
///
/// At most `limit` positions are kept, evenly spaced from the first to the
/// last, so results are deterministic.
fn sample_positions(source: &str, limit: usize) -> (Vec<Position>, usize) {
    let mut positions = Vec::new();
    let mut ineligible = 0;
    let mut line_start = 0;

    for (line_index, line) in source.split('\n').enumerate() {
        let line_end = line_start + line.len();
        let code = strip_trailing_comment(line);
        if !code.trim().is_empty() && lexical_region_at(source, line_start) == LexicalRegion::Code {
            let mut candidates = BTreeMap::new();
            let indent = code.len() - code.trim_start().len();
            let body = &code[indent..];
            let mut in_whitespace = false;
            for (relative, character) in body.char_indices() {
                if character.is_whitespace() {
                    in_whitespace = true;
                } else if in_whitespace {
                    candidates.insert(indent + relative, PrefixKind::Whitespace);
                    in_whitespace = false;
                }
            }
            let mut offset = indent;
            for token in metrics::tokens(body) {
                let start = code[offset..]
                    .find(token)
                    .map_or(offset, |found| offset + found);
                offset = start + token.len();
                candidates.insert(offset, PrefixKind::TokenEnd);
                for (typed, kind) in partial_prefixes(token) {
                    candidates.entry(start + typed).or_insert(kind);
                }
            }
            for (boundary, prefix) in candidates {
                let absolute = line_start + boundary;
                if cursor_context(source, absolute).is_some() {
                    positions.push(Position {
                        offset: absolute,
                        line_index,
                        line_start,
                        line_end,
                        prefix,
                    });
                } else {
                    ineligible += 1;
                }
            }
        }
        line_start = line_end + 1;
    }

    if limit > 0 && positions.len() > limit {
        let total = positions.len();
        let keep = (0..limit)
            .map(|index| {
                if limit == 1 {
                    0
                } else {
                    index * (total - 1) / (limit - 1)
                }
            })
            .collect::<BTreeSet<_>>();
        positions = positions
            .into_iter()
            .enumerate()
            .filter(|(index, _)| keep.contains(index))
            .map(|(_, position)| position)
            .collect();
    }

    (positions, ineligible)
}

fn add_replay_positions(
    positions: &mut Vec<Position>,
    source: &str,
    path: &Path,
    replay: &replay::MenuReplay,
) {
    for (position, offset) in replay.positions_for(path, source) {
        if positions.iter().any(|sample| sample.offset == offset)
            || cursor_context(source, offset).is_none()
        {
            continue;
        }
        let line_start = source[..offset].rfind('\n').map_or(0, |index| index + 1);
        let line_end = source[offset..]
            .find('\n')
            .map_or(source.len(), |relative| offset + relative);
        positions.push(Position {
            offset,
            line_index: position.line.saturating_sub(1),
            line_start,
            line_end,
            prefix: PrefixKind::Captured,
        });
    }
    positions.sort_by_key(|position| position.offset);
}

/// Byte offsets inside a word where a user is still typing it, with their
/// kinds. Numbers and punctuation have none.
fn partial_prefixes(token: &str) -> Vec<(usize, PrefixKind)> {
    let starts_word = token
        .chars()
        .next()
        .is_some_and(|first| first == '_' || first.is_alphabetic());
    if !starts_word || !token.chars().all(is_identifier_char) {
        return Vec::new();
    }
    let boundaries = token
        .char_indices()
        .map(|(index, _)| index)
        .skip(1)
        .collect::<Vec<_>>();
    let mut prefixes = Vec::new();
    for (typed, kind) in [
        (1, PrefixKind::Partial1),
        (2, PrefixKind::Partial2),
        (3, PrefixKind::Partial3),
    ] {
        if let Some(offset) = boundaries.get(typed - 1) {
            prefixes.push((*offset, kind));
        }
    }
    if boundaries.len() >= 4 {
        prefixes.push((boundaries[boundaries.len() - 1], PrefixKind::PartialNear));
    }
    prefixes
}

/// Text after the cursor must agree with the suggestion. The suggestion is
/// a continuation of the line as the author would type it, so the editor's
/// closers are already part of it whenever it closes brackets opened before
/// the cursor:
///
/// - if it closes none of them, the closers stay after it, as they are;
/// - if it closes some and ends with the closers, those are dropped from it,
///   so the line reads exactly as the suggestion does;
/// - otherwise the line would end with extra closers, so it is rejected.
fn agree_with_suffix(mut candidate: Candidate, suffix: &str) -> Option<Candidate> {
    if suffix.is_empty() {
        return Some(candidate);
    }
    let first_line_end = candidate.text.find('\n').unwrap_or(candidate.text.len());
    let first_line = &candidate.text[..first_line_end];
    if closes_outer_brackets(first_line) == 0 {
        return Some(candidate);
    }
    let trimmed = first_line.trim_end();
    let kept = trimmed.strip_suffix(suffix)?.len();
    if candidate.text[..kept].trim().is_empty() {
        return None;
    }
    candidate.text.replace_range(kept..first_line_end, "");
    Some(candidate)
}

/// How many closing brackets in `text` close a bracket opened before it.
fn closes_outer_brackets(text: &str) -> usize {
    let mut depth = 0usize;
    let mut outer = 0;
    for (index, character) in text.char_indices() {
        if !matches!(character, '(' | '[' | '{' | ')' | ']' | '}')
            || lexical_region_at(text, index) != LexicalRegion::Code
        {
            continue;
        }
        if matches!(character, '(' | '[' | '{') {
            depth += 1;
        } else if depth == 0 {
            outer += 1;
        } else {
            depth -= 1;
        }
    }
    outer
}

/// With the menu open, VS Code shows an inline suggestion only when the
/// replaced word plus the suggestion starts with the selected item's text.
fn extends_selection(
    candidate: Candidate,
    selected: Option<&MenuSelection>,
    _document: &str,
    _offset: usize,
) -> Option<Candidate> {
    let Some(selected) = selected else {
        return Some(candidate);
    };
    let full = format!("{}{}", selected.typed_prefix, candidate.text);
    full.starts_with(&selected.text).then_some(candidate)
}

/// The item VS Code would select in the open suggestion menu: the first menu
/// completion whose label continues the typed word. `None` when the menu
/// would be closed because nothing matches.
fn menu_selection(
    host: &AnalysisHost,
    luau: &EvalLuauProject,
    path: &Path,
    position: SourcePosition,
    document: &str,
    offset: usize,
) -> Option<String> {
    let word = word_before(document, offset);
    let after_member = document[..offset].ends_with(['.', ':']);
    if word.is_empty() && !after_member {
        return None;
    }
    let analysis = luau.analyze(
        host,
        path,
        &[LuauQuery {
            id: "completion".to_owned(),
            position,
            complete: true,
            operation: None,
            options: None,
        }],
    )?;
    select_menu_item(analysis.queries.first()?, word)
}

fn select_menu_item(query: &LuauQueryResult, word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    query
        .completion_metadata
        .iter()
        .filter(|(label, completion)| {
            let filter = completion.filter_text.as_deref().unwrap_or(label);
            filter.to_lowercase().starts_with(&lower)
        })
        .min_by_key(|(label, completion)| (completion.ranking_key(), *label))
        .map(|(label, completion)| {
            if completion.snippet.is_some() {
                label.clone()
            } else {
                completion.insert_text.as_ref().unwrap_or(label).clone()
            }
        })
}

fn parse_source(file: &EvalFile, source: String) -> bool {
    match file.kind {
        AnalysisSourceKind::Tua => matches!(
            scan_authored_syntax(&source),
            Ok(LuauRequireScanStatus::Checked)
        ),
        AnalysisSourceKind::Lua => crate::parse_raw_lua_source(&file.path, source).is_ok(),
        AnalysisSourceKind::Dialogue => {
            crate::dialogue_asset::parse_module_source(&file.path, &source).is_ok()
        }
    }
}

/// Every timed parse of `file`, after one untimed warm-up, with the source
/// copied outside the timed section. `None` when the file doesn't parse.
fn measure_parse(file: &EvalFile, repeats: usize) -> Option<Vec<u64>> {
    if !parse_source(file, file.source.clone()) {
        return None;
    }
    let mut samples = Vec::with_capacity(repeats.max(1));
    for _ in 0..repeats.max(1) {
        let source = file.source.clone();
        let started = Instant::now();
        std::hint::black_box(parse_source(file, source));
        samples.push(started.elapsed().as_nanos() as u64);
    }
    Some(samples)
}

fn parse_report(samples: Vec<(usize, Option<Vec<u64>>)>, budget_ms: f64) -> ParseReport {
    const MAX_BYTES: usize = 256 * 1024;
    let files = samples.len();
    let bytes = samples.iter().map(|(bytes, _)| bytes).sum();
    let parsed = samples
        .iter()
        .filter_map(|(bytes, nanos)| nanos.as_ref().map(|nanos| (*bytes, nanos)))
        .collect::<Vec<_>>();
    let mut latencies = parsed
        .iter()
        .flat_map(|(_, nanos)| nanos.iter().copied())
        .collect::<Vec<_>>();
    let mut by_size = BTreeMap::<String, Vec<u64>>::new();
    for (bytes, nanos) in &parsed {
        let bucket = match *bytes {
            0..4096 => "<4KiB",
            4096..16384 => "4-16KiB",
            16384..65536 => "16-64KiB",
            _ => ">=64KiB",
        };
        by_size
            .entry(bucket.to_owned())
            .or_default()
            .extend(nanos.iter().copied());
    }
    let mut throughputs = parsed
        .iter()
        .filter(|(bytes, _)| *bytes >= 512)
        .flat_map(|(bytes, nanos)| {
            nanos
                .iter()
                .map(move |nanos| *bytes as f64 / (*nanos as f64 / 1_000_000.0).max(1e-6))
        })
        .collect::<Vec<_>>();
    throughputs.sort_by(f64::total_cmp);
    let quantile = |values: &[f64], quantile: f64| {
        if values.is_empty() {
            0.0
        } else {
            values[((values.len() - 1) as f64 * quantile).round() as usize]
        }
    };
    let p5 = quantile(&throughputs, 0.05);

    ParseReport {
        files,
        bytes,
        failed: files - parsed.len(),
        samples: latencies.len(),
        latency_ms: Percentiles::of_ms_from_ns(&mut latencies),
        latency_ms_by_size: by_size
            .into_iter()
            .map(|(bucket, mut nanos)| (bucket, Percentiles::of_ms_from_ns(&mut nanos)))
            .collect(),
        throughput_bytes_per_ms_p50: quantile(&throughputs, 0.5),
        throughput_bytes_per_ms_p5: p5,
        recommended_max_bytes: ((p5 * budget_ms / 2.0) as usize).min(MAX_BYTES),
    }
}

/// Committed acceptance criteria. Phase 1 may ship only when every evaluated
/// gate set meets the limits for the languages that set is designed to test.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Thresholds {
    /// The backend that has to pass, normally `phase1`.
    pub backend: String,
    /// The Phase 1 configuration the gate evaluates. Gate runs use it in place
    /// of command-line settings, so they test exactly what was approved.
    #[serde(default)]
    pub phase1: Option<Phase1Thresholds>,
    /// Frozen exploratory Phase 2 policy. It does not change the Phase 1
    /// release gate and is consumed only with `--phase2-retrieval`.
    #[serde(default)]
    pub phase2_tuning: Option<Phase2TuningThresholds>,
    /// Frozen Phase 3 policy and its paired Phase 2-versus-combined gate.
    /// The CLI can validate this contract while statistical evaluation of
    /// held-out data remains categorically disabled.
    #[serde(default)]
    pub phase3: Option<Phase3Thresholds>,
    /// Acceptance criteria keyed by manifest set name. Each gate names only
    /// the languages that the corresponding dataset is intended to measure.
    pub sets: BTreeMap<String, GateSetThresholds>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phase3Thresholds {
    pub enabled_languages: Vec<String>,
    pub contexts: Vec<String>,
    pub min_score: f64,
    pub sets: BTreeMap<String, Phase3GateSetThresholds>,
}

impl Phase3Thresholds {
    pub fn config(&self) -> Result<Phase3TuningConfig, String> {
        if self.enabled_languages.is_empty() {
            return Err("phase3 enabled_languages must not be empty".to_owned());
        }
        let enabled_languages = self
            .enabled_languages
            .iter()
            .map(|language| match language.as_str() {
                "lua" | "tua" => Ok(language.clone()),
                _ => Err(format!(
                    "unknown Phase 3 language `{language}`; expected lua or tua"
                )),
            })
            .collect::<Result<BTreeSet<_>, _>>()?;
        if enabled_languages.len() != self.enabled_languages.len() {
            return Err("phase3 enabled_languages must not contain duplicates".to_owned());
        }
        if self.contexts.is_empty() {
            return Err("phase3 contexts must not be empty".to_owned());
        }
        if !self.min_score.is_finite() || !(0.0..=1.0).contains(&self.min_score) {
            return Err("phase3 min_score must be finite and between 0 and 1".to_owned());
        }
        let contexts = parse_contexts(self.contexts.iter().map(String::as_str))?;
        if contexts.len() != self.contexts.len() {
            return Err("phase3 contexts must not contain duplicates".to_owned());
        }
        let configured_languages = self
            .sets
            .values()
            .flat_map(|set| set.languages.keys().cloned())
            .collect::<BTreeSet<_>>();
        if configured_languages != enabled_languages {
            return Err(format!(
                "phase3 enabled_languages {:?} must exactly match gate languages {:?}",
                enabled_languages, configured_languages
            ));
        }
        for (set, thresholds) in &self.sets {
            if thresholds.languages.is_empty() {
                return Err(format!("phase3 gate set `{set}` names no languages"));
            }
            for (language, limits) in &thresholds.languages {
                limits.validate(set, language)?;
            }
        }
        Ok(Phase3TuningConfig {
            enabled_languages,
            contexts,
            min_score: self.min_score,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phase3GateSetThresholds {
    pub languages: BTreeMap<String, Phase3LanguageThresholds>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phase3LanguageThresholds {
    pub min_independent_suggestions: Option<usize>,
    pub min_incremental_correct_prefix_precision: Option<f64>,
    pub max_incremental_wrong_to_saved_ratio: Option<f64>,
    pub min_incremental_chars_saved_per_eligible: Option<f64>,
    pub min_combined_chars_saved_delta_per_eligible: Option<f64>,
    pub max_combined_wrong_to_saved_ratio_delta: Option<f64>,
    pub max_combined_correct_prefix_precision_drop: Option<f64>,
    pub max_combined_backend_latency_p95_ms: Option<f64>,
}

impl Phase3LanguageThresholds {
    fn validate(&self, set: &str, language: &str) -> Result<(), String> {
        let missing = [
            (
                "min_independent_suggestions",
                self.min_independent_suggestions.is_none(),
            ),
            (
                "min_incremental_correct_prefix_precision",
                self.min_incremental_correct_prefix_precision.is_none(),
            ),
            (
                "max_incremental_wrong_to_saved_ratio",
                self.max_incremental_wrong_to_saved_ratio.is_none(),
            ),
            (
                "min_incremental_chars_saved_per_eligible",
                self.min_incremental_chars_saved_per_eligible.is_none(),
            ),
            (
                "min_combined_chars_saved_delta_per_eligible",
                self.min_combined_chars_saved_delta_per_eligible.is_none(),
            ),
            (
                "max_combined_wrong_to_saved_ratio_delta",
                self.max_combined_wrong_to_saved_ratio_delta.is_none(),
            ),
            (
                "max_combined_correct_prefix_precision_drop",
                self.max_combined_correct_prefix_precision_drop.is_none(),
            ),
            (
                "max_combined_backend_latency_p95_ms",
                self.max_combined_backend_latency_p95_ms.is_none(),
            ),
        ]
        .into_iter()
        .filter_map(|(name, missing)| missing.then_some(name))
        .collect::<Vec<_>>();
        if !missing.is_empty() {
            return Err(format!(
                "phase3 gate `{set}` language `{language}` is missing limits: {}",
                missing.join(", ")
            ));
        }
        if self
            .min_independent_suggestions
            .is_some_and(|minimum| minimum == 0)
        {
            return Err(format!(
                "phase3 gate `{set}` language `{language}` min_independent_suggestions must be positive"
            ));
        }
        let bounded = [
            (
                "min_incremental_correct_prefix_precision",
                self.min_incremental_correct_prefix_precision,
                true,
            ),
            (
                "max_incremental_wrong_to_saved_ratio",
                self.max_incremental_wrong_to_saved_ratio,
                false,
            ),
            (
                "min_incremental_chars_saved_per_eligible",
                self.min_incremental_chars_saved_per_eligible,
                false,
            ),
            (
                "max_combined_backend_latency_p95_ms",
                self.max_combined_backend_latency_p95_ms,
                false,
            ),
        ];
        for (name, value, unit_interval) in bounded {
            let value = value.expect("missing values returned above");
            if !value.is_finite() || value < 0.0 {
                return Err(format!(
                    "phase3 gate `{set}` language `{language}` {name} must be finite and non-negative"
                ));
            }
            if unit_interval && value > 1.0 {
                return Err(format!(
                    "phase3 gate `{set}` language `{language}` {name} must be at most 1"
                ));
            }
        }
        for (name, value) in [
            (
                "min_combined_chars_saved_delta_per_eligible",
                self.min_combined_chars_saved_delta_per_eligible,
            ),
            (
                "max_combined_wrong_to_saved_ratio_delta",
                self.max_combined_wrong_to_saved_ratio_delta,
            ),
            (
                "max_combined_correct_prefix_precision_drop",
                self.max_combined_correct_prefix_precision_drop,
            ),
        ] {
            if !value.expect("missing values returned above").is_finite() {
                return Err(format!(
                    "phase3 gate `{set}` language `{language}` {name} must be finite"
                ));
            }
        }
        let precision_drop = self
            .max_combined_correct_prefix_precision_drop
            .expect("missing values returned above");
        if !(-1.0..=1.0).contains(&precision_drop) {
            return Err(format!(
                "phase3 gate `{set}` language `{language}` max_combined_correct_prefix_precision_drop must be between -1 and 1"
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phase2TuningThresholds {
    pub contexts: Vec<String>,
    pub min_prefix_chars: usize,
    pub min_support: usize,
    pub min_full_prefix_support: usize,
}

impl Phase2TuningThresholds {
    pub fn config(&self) -> Result<Phase2TuningConfig, String> {
        Ok(Phase2TuningConfig {
            contexts: parse_contexts(self.contexts.iter().map(String::as_str))?,
            min_prefix_chars: self.min_prefix_chars,
            min_support: self.min_support,
            min_full_prefix_support: self.min_full_prefix_support,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GateSetThresholds {
    pub languages: BTreeMap<String, LanguageThresholds>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phase1Thresholds {
    #[serde(default)]
    pub recall_variant: RecallVariant,
    /// Cursor contexts allowed to show suggestions, by label; all when unset.
    #[serde(default)]
    pub contexts: Option<Vec<String>>,
    #[serde(default)]
    pub min_prefix_chars: Option<usize>,
    #[serde(default)]
    pub dominance_ratio: Option<f64>,
    #[serde(default)]
    pub min_support: Option<usize>,
    #[serde(default)]
    pub min_full_prefix_support: Option<usize>,
    pub love_callbacks: bool,
    pub statement_snippets: bool,
    pub snippet_min_prefix_chars: usize,
}

impl Phase1Thresholds {
    pub fn config(&self) -> Result<Phase1Config, String> {
        let mut recall = RecallOptions::default();
        if let Some(chars) = self.min_prefix_chars {
            recall.min_prefix_chars = chars;
        }
        if let Some(ratio) = self.dominance_ratio {
            recall.dominance_ratio = ratio;
        }
        if let Some(support) = self.min_support {
            recall.min_support = support;
        }
        if let Some(support) = self.min_full_prefix_support {
            recall.min_full_prefix_support = support;
        }
        let contexts = self
            .contexts
            .as_ref()
            .map(|labels| parse_contexts(labels.iter().map(String::as_str)))
            .transpose()?;
        Ok(Phase1Config {
            recall_variant: self.recall_variant,
            contexts,
            recall,
            love_callbacks: self.love_callbacks,
            statement_snippets: self.statement_snippets,
            snippet_min_prefix_chars: self.snippet_min_prefix_chars,
        })
    }
}

/// Cursor contexts named by their labels, such as `open-paren`.
pub fn parse_contexts<'a>(
    labels: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeSet<CursorContext>, String> {
    labels
        .into_iter()
        .map(|label| {
            CursorContext::from_label(label.trim()).ok_or_else(|| {
                let known = CursorContext::ALL.map(CursorContext::label).join(", ");
                format!("unknown cursor context `{label}`; expected one of {known}")
            })
        })
        .collect()
}

/// Limits for one language. Every limit is optional; at least one must be
/// set. `min_suggestions` guards against a verdict from too few suggestions.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LanguageThresholds {
    pub min_suggestions: Option<usize>,
    pub min_exact_precision: Option<f64>,
    pub min_correct_prefix_precision: Option<f64>,
    pub max_incorrect_chars_per_eligible: Option<f64>,
    pub max_wrong_to_saved_ratio: Option<f64>,
    pub min_chars_saved_per_eligible: Option<f64>,
    pub max_backend_latency_p95_ms: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct GateResult {
    pub set: String,
    pub language: String,
    pub check: &'static str,
    pub actual: f64,
    pub limit: f64,
    pub passed: bool,
}

pub const PHASE1_REQUIRED_PREREQUISITES: [&str; 11] = [
    "heldout_quality",
    "external_quality",
    "menu_replay",
    "completion_performance",
    "inline_server_performance",
    "inline_client_no_stall",
    "inline_contended_delivery",
    "inline_client_responsiveness",
    "diagnostics_freshness",
    "scheduler_cache_hit",
    "validation_parse_distribution",
];

/// Aggregate release decision. Quality thresholds are only one prerequisite;
/// this artifact prevents a successful dataset gate from being mistaken for
/// permission to enable or advance the whole phase.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseGateArtifact {
    pub version: u32,
    pub prerequisites: BTreeMap<String, PhaseGatePrerequisite>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseGatePrerequisite {
    pub passed: bool,
    pub evidence: String,
    /// The report the evidence was read from, relative to the repository
    /// root. Required for a passed prerequisite.
    #[serde(default)]
    pub artifact: Option<String>,
    /// The commit that report records as its clean source tree. Required for
    /// a passed prerequisite.
    #[serde(default)]
    pub revision: Option<String>,
    /// The entry in the report's `checks` map that decides this
    /// prerequisite. Required for a passed prerequisite, so one report's
    /// unrelated passing checks never stand in for it.
    #[serde(default)]
    pub check: Option<String>,
}

pub const PHASE_GATE_VERSION: u32 = 2;

/// Checks the recorded prerequisites. `verify` inspects a passed
/// prerequisite's artifact (normally its recorded revision against the
/// repository) and returns why the evidence no longer applies.
pub fn check_phase_gate(
    artifact: &PhaseGateArtifact,
    verify: &dyn Fn(&PhaseGatePrerequisite) -> Result<(), String>,
) -> Vec<String> {
    let mut failures = Vec::new();
    if artifact.version != PHASE_GATE_VERSION {
        failures.push(format!(
            "unsupported phase-gate version {}",
            artifact.version
        ));
    }
    for name in PHASE1_REQUIRED_PREREQUISITES {
        match artifact.prerequisites.get(name) {
            None => failures.push(format!("missing prerequisite `{name}`")),
            Some(item) if item.evidence.trim().is_empty() => {
                failures.push(format!("prerequisite `{name}` has no evidence"));
            }
            Some(item) if !item.passed => {
                failures.push(format!(
                    "prerequisite `{name}` is not passed: {}",
                    item.evidence
                ));
            }
            Some(item)
                if item.artifact.is_none() || item.revision.is_none() || item.check.is_none() =>
            {
                failures.push(format!(
                    "prerequisite `{name}` is passed without naming its artifact, revision, and check"
                ));
            }
            Some(item) => {
                if let Err(reason) = verify(item) {
                    failures.push(format!(
                        "prerequisite `{name}` evidence does not hold: {reason}"
                    ));
                }
            }
        }
    }
    failures
}

/// Returned candidates the parse-distribution check needs before its rate is
/// worth reading.
pub const MIN_VALIDATION_RETURNED: usize = 100;
/// The share of returned candidates that must need at most one parse for
/// one-parse validation to be the common case.
pub const MIN_RETURNED_AT_MOST_ONE_PARSE_RATE: f64 = 0.5;

/// Whether the production host's validation usually needs one parse, over
/// every set in an evaluator report. The evaluator's host never has a warm
/// current-file cache, which matches the zero cache hits observed under real
/// scheduling.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationParseCheck {
    pub passed: bool,
    pub candidate_attempts: usize,
    pub returned: usize,
    pub returned_after_zero_parses: usize,
    pub returned_after_one_parse: usize,
    pub returned_after_two_parses: usize,
    pub at_most_one_parse_rate: f64,
    pub parses_per_candidate_attempt: f64,
    pub failures: Vec<String>,
}

pub fn validation_parse_check(report: &EvalReport) -> ValidationParseCheck {
    let mut validation = InlineValidationReport::default();
    for set in &report.sets {
        let set = &set.inline_validation;
        validation.candidate_attempts += set.candidate_attempts;
        validation.candidate_parses += set.candidate_parses;
        validation.baseline_parses += set.baseline_parses;
        validation.candidates_returned += set.candidates_returned;
        validation.returned_after_zero_parses += set.returned_after_zero_parses;
        validation.returned_after_one_parse += set.returned_after_one_parse;
        validation.returned_after_two_parses += set.returned_after_two_parses;
    }
    let returned = validation.candidates_returned;
    let at_most_one = validation.returned_after_zero_parses + validation.returned_after_one_parse;
    let rate = at_most_one as f64 / returned.max(1) as f64;
    let mut failures = Vec::new();
    if returned < MIN_VALIDATION_RETURNED {
        failures.push(format!(
            "only {returned} returned candidates; at least {MIN_VALIDATION_RETURNED} are needed"
        ));
    }
    if validation.returned_after_zero_parses != 0 {
        failures.push(format!(
            "{} candidates were returned without parsing",
            validation.returned_after_zero_parses
        ));
    }
    if rate < MIN_RETURNED_AT_MOST_ONE_PARSE_RATE {
        failures.push(format!(
            "{:.1}% of returned candidates used at most one parse; at least {:.0}% is required",
            rate * 100.0,
            MIN_RETURNED_AT_MOST_ONE_PARSE_RATE * 100.0
        ));
    }
    ValidationParseCheck {
        passed: failures.is_empty(),
        candidate_attempts: validation.candidate_attempts,
        returned,
        returned_after_zero_parses: validation.returned_after_zero_parses,
        returned_after_one_parse: validation.returned_after_one_parse,
        returned_after_two_parses: validation.returned_after_two_parses,
        at_most_one_parse_rate: rate,
        parses_per_candidate_attempt: (validation.candidate_parses + validation.baseline_parses)
            as f64
            / validation.candidate_attempts.max(1) as f64,
        failures,
    }
}

/// Checks every gate set (held-out and external) against the thresholds.
/// Anything the contract names but the report lacks fails: no gate set, a
/// missing backend or language, no eligible requests, too few suggestions,
/// or a language with no limits.
pub fn check_gates(report: &EvalReport, thresholds: &Thresholds) -> Vec<GateResult> {
    let mut results = Vec::new();
    let mut fail = |set: &str, language: &str, check| {
        results.push(GateResult {
            set: set.to_owned(),
            language: language.to_owned(),
            check,
            actual: 0.0,
            limit: 0.0,
            passed: false,
        });
    };
    let gate_sets = report
        .sets
        .iter()
        .filter(|set| set.role.is_some_and(SetRole::is_gate))
        .collect::<Vec<_>>();
    if gate_sets.is_empty() {
        fail("", "", "no gate set was evaluated");
    }
    let mut checks = Vec::new();
    for set in gate_sets {
        let Some(set_thresholds) = thresholds.sets.get(&set.name) else {
            fail(&set.name, "", "the gate set has no thresholds");
            continue;
        };
        if set_thresholds.languages.is_empty() {
            fail(&set.name, "", "the gate set names no languages");
            continue;
        }
        let Some(backend) = set.backends.get(&thresholds.backend) else {
            fail(&set.name, "", "the thresholds' backend was not evaluated");
            continue;
        };
        for (language, limits) in &set_thresholds.languages {
            let Some(summary) = backend
                .by_language
                .get(language)
                .filter(|summary| summary.eligible > 0)
            else {
                fail(&set.name, language, "no eligible requests in this language");
                continue;
            };
            let latency_ms = summary.backend_latency_us.p95 / 1_000.0;
            let limited = [
                (
                    "min_suggestions",
                    summary.suggested as f64,
                    limits.min_suggestions.map(|limit| limit as f64),
                    true,
                ),
                (
                    "min_exact_precision",
                    summary.exact_precision,
                    limits.min_exact_precision,
                    true,
                ),
                (
                    "min_correct_prefix_precision",
                    summary.correct_prefix_precision,
                    limits.min_correct_prefix_precision,
                    true,
                ),
                (
                    "max_incorrect_chars_per_eligible",
                    summary.incorrect_chars_per_eligible,
                    limits.max_incorrect_chars_per_eligible,
                    false,
                ),
                (
                    "max_wrong_to_saved_ratio",
                    summary.wrong_to_saved_ratio,
                    limits.max_wrong_to_saved_ratio,
                    false,
                ),
                (
                    "min_chars_saved_per_eligible",
                    summary.chars_saved_per_eligible,
                    limits.min_chars_saved_per_eligible,
                    true,
                ),
                (
                    "max_backend_latency_p95_ms",
                    latency_ms,
                    limits.max_backend_latency_p95_ms,
                    false,
                ),
            ];
            if limited.iter().all(|(_, _, limit, _)| limit.is_none()) {
                fail(&set.name, language, "this language has no limits");
                continue;
            }
            for (check, actual, limit, is_minimum) in limited {
                let Some(limit) = limit else {
                    continue;
                };
                checks.push(GateResult {
                    set: set.name.clone(),
                    language: language.clone(),
                    check,
                    actual,
                    limit,
                    passed: if is_minimum {
                        actual >= limit
                    } else {
                        actual <= limit
                    },
                });
            }
        }
    }
    results.extend(checks);
    results
}

pub const PHASE3_BASELINE_BACKEND: &str = "phase2-tuning-phase1-plus-project-common-prefix";
pub const PHASE3_INCREMENTAL_BACKEND: &str = "phase3-ngram-incremental";
pub const PHASE3_COMBINED_BACKEND: &str = "phase3-phase2-plus-ngram-fallback";

/// Checks the frozen Phase 3 policy against paired Phase 2 and combined
/// reports. The CLI still refuses to produce such a report from held-out or
/// external data; this checker exists so the contract can be reviewed and
/// unit-tested before either frozen dataset is spent.
pub fn check_phase3_gates(report: &EvalReport, thresholds: &Thresholds) -> Vec<GateResult> {
    let failure = |set: &str, language: &str, check: &'static str| GateResult {
        set: set.to_owned(),
        language: language.to_owned(),
        check,
        actual: 0.0,
        limit: 0.0,
        passed: false,
    };
    let mut results = Vec::new();
    let Some(phase3) = thresholds.phase3.as_ref() else {
        results.push(failure("", "", "phase3 thresholds are missing"));
        return results;
    };
    let config = match phase3.config() {
        Ok(config) => config,
        Err(_) => {
            results.push(failure("", "", "phase3 thresholds are invalid"));
            return results;
        }
    };
    let gate_sets = report
        .sets
        .iter()
        .filter(|set| set.role.is_some_and(SetRole::is_gate))
        .collect::<Vec<_>>();
    if gate_sets.is_empty() {
        results.push(failure("", "", "no gate set was evaluated"));
        return results;
    }
    let evaluated_names = gate_sets
        .iter()
        .map(|set| set.name.as_str())
        .collect::<BTreeSet<_>>();
    for required in phase3.sets.keys() {
        if !evaluated_names.contains(required.as_str()) {
            results.push(failure(
                required,
                "",
                "the configured Phase 3 gate set was not evaluated",
            ));
        }
    }

    for set in gate_sets {
        let Some(set_thresholds) = phase3.sets.get(&set.name) else {
            let has_enabled_eligible = config.enabled_languages.iter().any(|language| {
                set.backends.values().any(|backend| {
                    backend
                        .by_language
                        .get(language)
                        .is_some_and(|summary| summary.eligible > 0)
                })
            });
            if has_enabled_eligible {
                results.push(failure(
                    &set.name,
                    "",
                    "the gate set has eligible Phase 3 languages but no thresholds",
                ));
            }
            continue;
        };
        let Some(baseline) = set.backends.get(PHASE3_BASELINE_BACKEND) else {
            results.push(failure(
                &set.name,
                "",
                "the Phase 2 baseline backend was not evaluated",
            ));
            continue;
        };
        let Some(incremental) = set.backends.get(PHASE3_INCREMENTAL_BACKEND) else {
            results.push(failure(
                &set.name,
                "",
                "the incremental Phase 3 backend was not evaluated",
            ));
            continue;
        };
        let Some(combined) = set.backends.get(PHASE3_COMBINED_BACKEND) else {
            results.push(failure(
                &set.name,
                "",
                "the combined Phase 3 backend was not evaluated",
            ));
            continue;
        };

        for (language, limits) in &set_thresholds.languages {
            let Some(baseline) = baseline
                .by_language
                .get(language)
                .filter(|summary| summary.eligible > 0)
            else {
                results.push(failure(
                    &set.name,
                    language,
                    "the Phase 2 baseline has no eligible requests",
                ));
                continue;
            };
            let Some(incremental) = incremental
                .by_language
                .get(language)
                .filter(|summary| summary.eligible > 0)
            else {
                results.push(failure(
                    &set.name,
                    language,
                    "the incremental Phase 3 backend has no eligible requests",
                ));
                continue;
            };
            let Some(combined) = combined
                .by_language
                .get(language)
                .filter(|summary| summary.eligible > 0)
            else {
                results.push(failure(
                    &set.name,
                    language,
                    "the combined Phase 3 backend has no eligible requests",
                ));
                continue;
            };
            let independent = set
                .backends
                .get(PHASE3_INCREMENTAL_BACKEND)
                .and_then(|backend| backend.independent_suggestions_by_language.get(language))
                .copied()
                .unwrap_or(0) as f64;
            let checks = [
                (
                    "min_independent_suggestions",
                    independent,
                    limits.min_independent_suggestions.map(|limit| limit as f64),
                    true,
                ),
                (
                    "min_incremental_correct_prefix_precision",
                    incremental.correct_prefix_precision,
                    limits.min_incremental_correct_prefix_precision,
                    true,
                ),
                (
                    "max_incremental_wrong_to_saved_ratio",
                    incremental.wrong_to_saved_ratio,
                    limits.max_incremental_wrong_to_saved_ratio,
                    false,
                ),
                (
                    "min_incremental_chars_saved_per_eligible",
                    incremental.chars_saved_per_eligible,
                    limits.min_incremental_chars_saved_per_eligible,
                    true,
                ),
                (
                    "min_combined_chars_saved_delta_per_eligible",
                    combined.chars_saved_per_eligible - baseline.chars_saved_per_eligible,
                    limits.min_combined_chars_saved_delta_per_eligible,
                    true,
                ),
                (
                    "max_combined_wrong_to_saved_ratio_delta",
                    combined.wrong_to_saved_ratio - baseline.wrong_to_saved_ratio,
                    limits.max_combined_wrong_to_saved_ratio_delta,
                    false,
                ),
                (
                    "max_combined_correct_prefix_precision_drop",
                    baseline.correct_prefix_precision - combined.correct_prefix_precision,
                    limits.max_combined_correct_prefix_precision_drop,
                    false,
                ),
                (
                    "max_combined_backend_latency_p95_ms",
                    combined.backend_latency_us.p95 / 1_000.0,
                    limits.max_combined_backend_latency_p95_ms,
                    false,
                ),
            ];
            for (check, actual, limit, minimum) in checks {
                let Some(limit) = limit else {
                    results.push(failure(
                        &set.name,
                        language,
                        "the Phase 3 language is missing limits",
                    ));
                    break;
                };
                results.push(GateResult {
                    set: set.name.clone(),
                    language: language.clone(),
                    check,
                    actual,
                    limit,
                    passed: actual.is_finite()
                        && if minimum {
                            actual >= limit
                        } else {
                            actual <= limit
                        },
                });
            }
        }
    }
    results
}

#[cfg(test)]
mod tests;
