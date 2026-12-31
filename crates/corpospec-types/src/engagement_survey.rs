//! Engagement survey + per-cohort results
//!
//! Captures employee Net Promoter Score (eNPS), pulse surveys, and
//! culture-dimension scores. ISO 30414 §7 (workforce engagement
//! metric) maps onto this structure. Survey responses must be
//! pseudonymised and aggregated to cohort granularity to honour GDPR
//! Art. 5(1)(c) — data minimisation.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Survey type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SurveyKind {
    /// Employee Net Promoter Score (single question, -100..100).
    Enps,
    /// Quarterly engagement.
    Engagement,
    /// Lightweight pulse / weekly.
    Pulse,
    /// Manager effectiveness.
    ManagerEffectiveness,
    /// Diversity, Equity, Inclusion, Belonging.
    Deib,
    /// Exit survey (leavers).
    Exit,
    /// Onboarding satisfaction.
    OnboardingExperience,
    Other,
}

/// Survey status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SurveyStatus {
    Draft,
    Open,
    Closed,
    Analysed,
    Archived,
}

/// Per-question rollup (aggregate across respondents in a cohort).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct QuestionRollup {
    /// Question key (stable across surveys for trend analysis).
    pub key: String,
    pub text: String,
    /// Mean response on a 1-5 Likert or single-numeric question.
    pub mean: f64,
    pub median: f64,
    pub stddev: f64,
    /// Response count (informs statistical significance).
    pub n: i32,
}

/// Cohort breakdown (e.g. by tenure-band, role-family, region).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CohortResult {
    /// Cohort label (e.g. "tenure_0_to_1y", "region_dach").
    pub cohort: String,
    pub size: i32,
    pub response_count: i32,
    /// eNPS, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enps: Option<f64>,
    pub question_rollups: Vec<QuestionRollup>,
}

/// Engagement survey.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EngagementSurvey {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub kind: SurveyKind,
    pub name: String,
    pub open_at: IsoDate,
    pub close_at: IsoDate,
    pub population_size: i32,
    pub response_count: i32,
    /// Overall eNPS (only for kind == Enps).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enps: Option<f64>,
    pub cohort_results: Vec<CohortResult>,
    pub status: SurveyStatus,
    /// PathRef into the methodology / vendor description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub methodology_ref: Option<PathRef>,
    /// Retention 3 years (BGB §195 default civil claims).
    pub retention_until: IsoDate,
    /// Minimum cohort size below which results are suppressed to
    /// protect anonymity (typical: 5).
    pub anonymity_floor: i32,
}

impl EngagementSurvey {
    /// Response rate pct.
    pub fn response_rate_pct(&self) -> f64 {
        if self.population_size == 0 {
            0.0
        } else {
            (self.response_count as f64 / self.population_size as f64) * 100.0
        }
    }

    /// Check the declared floor and feasible counts for each disclosed
    /// score, cohort and question. Overlapping cohorts are independent.
    /// This count check alone cannot establish anonymity.
    pub fn respects_anonymity_floor(&self) -> bool {
        let floor = self.anonymity_floor;
        let responses = self.response_count;
        floor > 0
            && (0..=self.population_size).contains(&responses)
            && (self.enps.is_none() || responses >= floor)
            && self.cohort_results.iter().all(|cohort| {
                let n = cohort.response_count;
                cohort.size <= self.population_size
                    && (floor..=cohort.size.min(responses)).contains(&n)
                    && responses - n <= self.population_size - cohort.size
                    && cohort
                        .question_rollups
                        .iter()
                        .all(|q| (floor..=n).contains(&q.n))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_survey() -> EngagementSurvey {
        EngagementSurvey {
            id: PathRef("people/engagement/2026-q2".into()),
            entity: PathRef("entity/sample-entity".into()),
            kind: SurveyKind::Enps,
            name: "2026 Q2 eNPS pulse".into(),
            open_at: IsoDate("2026-06-01".into()),
            close_at: IsoDate("2026-06-15".into()),
            population_size: 40,
            response_count: 34,
            enps: Some(54.0),
            cohort_results: vec![CohortResult {
                cohort: "all".into(),
                size: 40,
                response_count: 34,
                enps: Some(54.0),
                question_rollups: vec![QuestionRollup {
                    key: "enps".into(),
                    text: "How likely are you to recommend working here?".into(),
                    mean: 9.1,
                    median: 9.0,
                    stddev: 1.2,
                    n: 34,
                }],
            }],
            status: SurveyStatus::Analysed,
            methodology_ref: None,
            retention_until: IsoDate("2029-06-15".into()),
            anonymity_floor: 5,
        }
    }

    #[test]
    fn response_rate_pct() {
        let s = sample_survey();
        assert!((s.response_rate_pct() - 85.0).abs() < 1e-9);
    }

    #[test]
    fn respects_anonymity_floor() {
        let s = sample_survey();
        assert!(s.respects_anonymity_floor());
    }

    #[test]
    fn a_large_cohort_does_not_cover_a_suppressed_or_impossible_question_count() {
        let mut s = sample_survey();
        for (answers, valid) in [(0, false), (4, false), (5, true), (34, true), (35, false)] {
            s.cohort_results[0].question_rollups[0].n = answers;
            assert_eq!(s.respects_anonymity_floor(), valid);
        }
        s.cohort_results.clear();
        s.response_count = 4;
        assert!(
            !s.respects_anonymity_floor(),
            "a headline score is disclosed"
        );
        s.enps = None;
        assert!(s.respects_anonymity_floor(), "no result is disclosed");
        s.anonymity_floor = 0;
        assert!(!s.respects_anonymity_floor());
    }

    #[test]
    fn a_cohort_must_leave_room_for_every_other_response() {
        let mut s = sample_survey();
        s.cohort_results[0].size = 35;
        s.cohort_results[0].question_rollups[0].n = 28;
        s.cohort_results[0].response_count = 28;
        assert!(
            !s.respects_anonymity_floor(),
            "six respondents cannot fit in five places"
        );
        s.cohort_results[0].response_count = 29;
        assert!(s.respects_anonymity_floor());
    }

    #[test]
    fn detects_anonymity_floor_violation() {
        let mut s = sample_survey();
        s.cohort_results.push(CohortResult {
            cohort: "ic-leadership-de".into(),
            size: 3,
            response_count: 3, // below floor of 5
            enps: Some(33.0),
            question_rollups: vec![],
        });
        assert!(!s.respects_anonymity_floor());
    }
}
