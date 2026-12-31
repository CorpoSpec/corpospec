//! Performance review cycle + per-person review
//!
//! Cycles run on a fixed cadence (annual, semester, quarterly).
//! Each Review captures self + manager + optional 360° inputs,
//! produces ratings, and yields a calibration outcome.
//! Calibration outputs feed promotion + comp recommendations; ISO
//! 30414 §6 (workforce productivity), GDPR Art. 88 (employment
//! processing transparency), and EU 2022/2381 (Directors' gender
//! balance) all consume the aggregated data.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Cycle cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReviewCadence {
    Annual,
    Semester,
    Quarterly,
    Continuous,
    AdHoc,
}

/// Cycle lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReviewCycleStatus {
    Planned,
    Open,
    CalibrationInProgress,
    Closed,
    Cancelled,
}

/// Calibration outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CalibrationOutcome {
    /// Original manager rating stood post-calibration.
    Confirmed,
    /// Rating was raised in calibration.
    RaisedInCalibration,
    /// Rating was lowered in calibration.
    LoweredInCalibration,
    NoCalibration,
}

/// Performance rating bands, ordered from lowest to highest for calibration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PerformanceRating {
    DoesNotMeet,
    PartiallyMeets,
    Meets,
    Exceeds,
    GreatlyExceeds,
}

/// 9-box position (performance × potential).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NineBoxPosition {
    /// Low perf / low potential.
    Risk,
    /// Low perf / mid potential.
    Inconsistent,
    /// Low perf / high potential.
    Enigma,
    /// Mid perf / low potential.
    EffectiveContributor,
    /// Mid perf / mid potential.
    CorePlayer,
    /// Mid perf / high potential.
    Growth,
    /// High perf / low potential.
    TrustedProfessional,
    /// High perf / mid potential.
    HighPerformer,
    /// High perf / high potential.
    StarTalent,
}

/// Review cycle (per-entity, per-period).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ReviewCycle {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub name: String,
    pub cadence: ReviewCadence,
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub self_review_deadline: IsoDate,
    pub manager_review_deadline: IsoDate,
    pub calibration_deadline: IsoDate,
    pub status: ReviewCycleStatus,
    /// PathRef to the comp-pool decision the calibration feeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["compensation-history"])))]
    pub comp_pool_ref: Option<PathRef>,
}

/// 360° input from a peer / report / cross-functional partner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PeerInput {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub reviewer: PathRef,
    /// Reviewer's relationship (peer/report/cross-func/external).
    pub relationship: String,
    pub feedback_summary: String,
}

/// Per-person review within a cycle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Review {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["performance-review-cycle"])))]
    pub cycle: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub person: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub manager: PathRef,
    /// Self-rating (employee assessment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_rating: Option<PerformanceRating>,
    /// Manager initial rating (pre-calibration).
    pub manager_rating: PerformanceRating,
    /// Post-calibration final rating.
    pub final_rating: PerformanceRating,
    pub calibration_outcome: CalibrationOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nine_box: Option<NineBoxPosition>,
    /// Whether the person should be promoted next cycle.
    pub promotion_recommended: bool,
    /// Suggested comp-band move (% increase) per calibration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_comp_change_pct: Option<f64>,
    /// 360° inputs (anonymised stub — actual evidence in evidence_ref).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub peer_inputs: Vec<PeerInput>,
    /// PathRef to the signed performance-review record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub evidence_ref: Option<PathRef>,
    pub completed_at: IsoDate,
    /// Retention 10 years (HGB §257) + 3 years general civil claims
    /// (BGB §195).
    pub retention_until: IsoDate,
    pub pii_class: PiiClass,
}
